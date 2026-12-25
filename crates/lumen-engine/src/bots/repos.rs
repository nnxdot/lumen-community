//! A bot working on her repositories (BOTS-03, as the current Lumen's Branches & PRs, `docs/CHANNELS.md`).
//!
//! - **Which repositories**: the projects she names in the bot's Settings (`bot.repos`), git ones only. None at first.
//! - **Never her project's folder.** `repo_checkout` makes a copy of its own inside the bot's folder
//!   (`bots/<id>/work/<project>-<branch>`), cloned from her project without hard links, on a new branch under the bot's
//!   own prefix (`lumi/<branch>`), from her project's current commit. The copy's way back to her project is closed
//!   (`pushurl` names no repository), so a `git push` from it goes nowhere.
//! - **Pushing only through the gate.** `repo_push` is the one way out: the engine itself, never the bot's agent,
//!   takes the branch from the copy and gives it to her project as the same branch (`to: "project"`, a fetch that only
//!   moves forward and never into a branch she has checked out), or pushes it from her project to its `origin`
//!   (`to: "origin"`, with her project's own git settings, no hooks of the copy's, never forced). The branch name is
//!   always the bot's prefix and a name it checked out; `main`, `master` and the rest are never written.
//! - **Levels**: checking out writes files only in the bot's own folder (Auto-edit or more); pushing reaches her
//!   project and her remote (Auto or more). Both are judged at the job's level, which for a job from a channel or a
//!   webhook is the lower of the bot's and that place's.
//!
//! What this leaves: it is not a sandbox. An agent at Auto or Full access runs commands as the person, and one set on
//! it can write anywhere she can; at Plan and Auto-edit its agent asks before any command.

use std::{path::PathBuf, sync::Arc};

use lumen_proto::*;
use serde_json::{Value, json};

use crate::{
    engine::{ApiError, ApiResult, Engine},
    tools::Fail,
};

#[derive(Default)]
pub(crate) struct ReposSt {
    pub by_bot: std::collections::HashMap<Id, Vec<Id>>,
}

/// The branch prefix of a bot: its name in lower case, letters and digits joined by `-`, and `/`.
pub(crate) fn prefix(name: &str) -> String {
    let mut s = String::new();
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            s.push(c.to_ascii_lowercase());
        } else if !s.ends_with('-') && !s.is_empty() {
            s.push('-');
        }
    }
    let s = s.trim_end_matches('-').to_string();
    format!("{}/", if s.is_empty() { "bot".to_string() } else { crate::util::cap_chars(&s, 24) })
}

/// A branch name the gate writes after the prefix: letters, digits, `.`, `_`, `-` and `/` between parts that start
/// with a letter, digit or `_`; no `..`, no part ending `.` or `.lock`; at most 80 characters.
pub(crate) fn branch_ok(b: &str) -> bool {
    !b.is_empty()
        && b.len() <= 80
        && !b.contains("..")
        && b.split('/').all(|p| {
            !p.is_empty()
                && p.chars().next().is_some_and(|c| c.is_ascii_alphanumeric() || c == '_')
                && p.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
                && !p.ends_with('.')
                && !p.ends_with(".lock")
        })
}

fn slug(s: &str) -> String {
    s.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect::<String>().chars().take(40).collect()
}

/// Listed for a bot that works on repositories.
pub(crate) fn listed() -> Vec<Value> {
    vec![
        json!({"name": "repo_checkout", "description": "Makes your own copy of one of the person's repositories (one named in your settings), on a new branch of yours, and gives its folder: work, edit and commit there, never in the person's own folder. Needs Auto-edit or more.",
            "inputSchema": {"type": "object", "properties": {"projectId": {"type": "string"}, "branch": {"type": "string", "description": "A short name; it becomes <your prefix>/<name>"}}, "required": ["projectId", "branch"]}}),
        json!({"name": "repo_push", "description": "Gives your branch from your copy to the person's repository (to: project, as the same branch) or pushes it to its remote (to: origin). The only way your work leaves your copy; never forced, never to main. Needs Auto or more.",
            "inputSchema": {"type": "object", "properties": {"projectId": {"type": "string"}, "branch": {"type": "string"}, "to": {"type": "string", "enum": ["project", "origin"]}}, "required": ["projectId", "branch"]}}),
    ]
}

fn rank(a: Access) -> u8 {
    match a {
        Access::Plan | Access::Unknown => 0,
        Access::AcceptEdits => 1,
        Access::Auto => 2,
        Access::FullAccess => 3,
    }
}

impl Engine {
    pub(crate) async fn load_repos(&self) {
        let rows = self
            .store
            .read(|db| {
                db.execute_batch("CREATE TABLE IF NOT EXISTS bot_repos(bot_id TEXT PRIMARY KEY, json TEXT NOT NULL);")?;
                let mut q = db.prepare("SELECT bot_id, json FROM bot_repos")?;
                let rows: Vec<(String, String)> =
                    q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
                Ok(rows)
            })
            .await
            .unwrap_or_default();
        let mut st = self.lock();
        for (b, j) in rows {
            if let Ok(v) = serde_json::from_str::<Vec<Id>>(&j) {
                st.repos.by_bot.insert(b, v);
            }
        }
    }

    pub(crate) fn bot_repos_call(&self, p: Value) -> ApiResult<Value> {
        let q: BotReposParams = serde_json::from_value(p).map_err(|e| ApiError::bad(e.to_string()))?;
        let mut st = self.lock();
        let name = st.bots.rec(&q.id).map(|r| r.bot.name.clone()).ok_or_else(|| ApiError::not_found("no such bot"))?;
        if let Some(list) = q.repos {
            if list.len() > BOT_REPOS_MOST {
                return Err(ApiError::bad(format!("at most {BOT_REPOS_MOST} repositories")));
            }
            for id in &list {
                let p = st.projects.get(id).ok_or_else(|| ApiError::not_found("no such project"))?;
                if !p.is_git {
                    return Err(ApiError::bad(format!("{} is not a git repository", p.name)));
                }
            }
            let mut list = list;
            list.dedup();
            let (b, j) = (q.id.clone(), serde_json::to_string(&list).expect("serializes"));
            self.store.write(move |db| {
                db.execute(
                    "INSERT INTO bot_repos(bot_id, json) VALUES(?1, ?2) ON CONFLICT(bot_id) DO UPDATE SET json=excluded.json",
                    rusqlite::params![b, j],
                )?;
                Ok(())
            });
            st.repos.by_bot.insert(q.id.clone(), list);
        }
        let repos = st.repos.by_bot.get(&q.id).cloned().unwrap_or_default();
        Ok(serde_json::to_value(BotReposReply { repos, prefix: prefix(&name) }).expect("serializes"))
    }

    pub(crate) fn repos_bot_gone(&self, bot_id: &str) {
        self.lock().repos.by_bot.remove(bot_id);
        let b = bot_id.to_string();
        self.store.write(move |db| {
            db.execute("DELETE FROM bot_repos WHERE bot_id=?1", [b])?;
            Ok(())
        });
    }

    /// Whether a bot works on any repository (its jobs are then given the two tools).
    pub(crate) fn bot_has_repos(&self, st: &crate::engine::State, bot_id: &str) -> bool {
        st.repos.by_bot.get(bot_id).is_some_and(|l| !l.is_empty())
    }

    /// `repo_checkout` and `repo_push`, judged at the job's level.
    pub(crate) async fn tool_repo(
        self: &Arc<Self>,
        bot_id: &str,
        bot_name: &str,
        level: Access,
        name: &str,
        args: &Value,
    ) -> Result<String, Fail> {
        let arg = |k: &str| args.get(k).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
        let need = if name == "repo_push" { Access::Auto } else { Access::AcceptEdits };
        if rank(level) < rank(need) {
            return Err(Fail::Refused(
                ToolRefusal::Level,
                format!("This needs {} or more, and you work at {}. Nothing was done.", if need == Access::Auto { "Auto" } else { "Auto-edit" }, level.as_str()),
            ));
        }
        let bad = |w: &str| Fail::Refused(ToolRefusal::Bad, format!("{w}. Nothing was done."));
        let pid = arg("projectId").ok_or_else(|| bad("Say which repository (projectId)"))?;
        let branch = arg("branch").ok_or_else(|| bad("Say the branch's name"))?;
        let pre = prefix(bot_name);
        let branch = branch.strip_prefix(&pre).unwrap_or(&branch).to_string();
        if !branch_ok(&branch) {
            return Err(bad("A branch name is letters, digits, '.', '_', '-' and '/', at most 80"));
        }
        let (project, allowed, folder) = {
            let st = self.lock();
            let allowed = st.repos.by_bot.get(bot_id).is_some_and(|l| l.contains(&pid));
            (st.projects.get(&pid).cloned(), allowed, self.home.join("bots").join(bot_id).join("work"))
        };
        let Some(project) = project.filter(|p| p.is_git) else {
            return Err(Fail::Refused(ToolRefusal::NotFound, "No such repository. Nothing was done.".into()));
        };
        if !allowed {
            return Err(Fail::Refused(
                ToolRefusal::Level,
                format!("{} is not among the repositories the person lets you work on. Nothing was done. Tell the person.", project.name),
            ));
        }
        let full = format!("{pre}{branch}");
        let copy: PathBuf = folder.join(format!("{}-{}", slug(&project.name), slug(&branch)));
        let theirs = PathBuf::from(&project.path);
        let git = |cwd: PathBuf, a: Vec<String>| async move {
            let a: Vec<&str> = a.iter().map(String::as_str).collect();
            crate::git::exec(&cwd, &a, &[], None).await
        };
        let s = |x: &str| x.to_string();
        if name == "repo_checkout" {
            if copy.join(".git").is_dir() {
                return Ok(format!("Your copy is at {} on branch {full}. Work there.", crate::proc::display_path(&copy)));
            }
            tokio::fs::create_dir_all(&folder).await.map_err(|e| Fail::Failed(e.to_string()))?;
            let head = git(theirs.clone(), vec![s("rev-parse"), s("HEAD")]).await.map_err(Fail::Failed)?;
            let head = String::from_utf8_lossy(&head).trim().to_string();
            git(folder.clone(), vec![s("clone"), s("--no-hardlinks"), s("--quiet"), s("--origin"), s("project"), theirs.display().to_string(), copy.display().to_string()])
                .await
                .map_err(Fail::Failed)?;
            git(copy.clone(), vec![s("checkout"), s("--quiet"), s("-b"), full.clone(), head]).await.map_err(Fail::Failed)?;
            // The way back is closed: only repo_push gives work to her project.
            git(copy.clone(), vec![s("remote"), s("set-url"), s("--push"), s("project"), s("lumen-gate:use-repo_push")]).await.map_err(Fail::Failed)?;
            return Ok(format!(
                "Made your copy of {} at {}, on branch {full}. Edit and commit there; give it back with repo_push.",
                project.name,
                crate::proc::display_path(&copy)
            ));
        }
        // repo_push
        if !copy.join(".git").is_dir() {
            return Err(bad("There is no copy of that branch: make it with repo_checkout first"));
        }
        let to = arg("to").unwrap_or_else(|| "project".into());
        let refname = format!("refs/heads/{full}");
        // The commit the copy's branch is at, read from the copy, then taken into her repository by her repository.
        let sha = git(copy.clone(), vec![s("rev-parse"), s("--verify"), format!("{refname}^{{commit}}")]).await.map_err(|_| bad("Your copy has no such branch"))?;
        let sha = String::from_utf8_lossy(&sha).trim().to_string();
        match to.as_str() {
            "project" => {
                git(theirs.clone(), vec![s("-c"), s("core.hooksPath=.lumen-no-hooks"), s("fetch"), s("--quiet"), s("--no-tags"), s("--no-write-fetch-head"), copy.display().to_string(), format!("{refname}:{refname}")])
                    .await
                    .map_err(|e| Fail::Failed(format!("Her repository did not take it: {e}")))?;
                Ok(format!("Gave {full} ({}) to {} as the branch {full}.", &sha[..sha.len().min(10)], project.name))
            }
            "origin" => {
                let hidden = format!("refs/lumen-bots/{full}");
                git(theirs.clone(), vec![s("-c"), s("core.hooksPath=.lumen-no-hooks"), s("fetch"), s("--quiet"), s("--no-tags"), s("--no-write-fetch-head"), copy.display().to_string(), format!("+{refname}:{hidden}")])
                    .await
                    .map_err(Fail::Failed)?;
                // Round 15: the engine's own push, with Lumen's own GitHub sign-in for this one process.
                let env = self.git_push_env().await;
                let env: Vec<(&str, &std::ffi::OsStr)> = env.iter().map(|(k, v)| (k.as_str(), v.as_os_str())).collect();
                let push = [s("push"), s("--quiet"), s("--no-verify"), s("origin"), format!("{sha}:{refname}")];
                let push: Vec<&str> = push.iter().map(String::as_str).collect();
                let pushed = crate::git::exec(&theirs, &push, &env, None).await;
                let _ = git(theirs.clone(), vec![s("update-ref"), s("-d"), hidden]).await;
                pushed.map_err(|e| Fail::Failed(format!("The push was refused: {e}")))?;
                Ok(format!("Pushed {full} ({}) to {}'s origin.", &sha[..sha.len().min(10)], project.name))
            }
            _ => Err(bad("to is project or origin")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_the_gate_writes() {
        assert_eq!(prefix("Lumi"), "lumi/");
        assert_eq!(prefix("Code Helper!"), "code-helper/");
        assert!(branch_ok("fix-build"));
        assert!(branch_ok("fix/ci.yml_2"));
        assert!(!branch_ok("../main"));
        assert!(!branch_ok("a//b"));
        assert!(!branch_ok("x.lock"));
        assert!(!branch_ok("-x"));
        assert!(!branch_ok("a b"));
    }
}
