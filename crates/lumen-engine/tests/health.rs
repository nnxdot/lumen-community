//! HEALTH.md (round 9, lane repair): Check Lumen and Repair, Repair by itself and Done by itself, the diagnostics file,
//! backups with Restore and Reset Workspace, a restart asked from a device, and the `lumen` command. On the real
//! engine through the client, with the fake agent and an empty search path; the command is the engine's own program
//! run against a test's data folder, with a test's home folder. Nothing reaches a network.
#![allow(dead_code)]

mod common;

use std::path::Path;

use common::*;
use lumen_proto::*;

async fn thread_in(h: &Harness, c: &lumen_client::Client, ev: &mut Events, text: &str) -> String {
    let repo = h.repo(&format!("p{}", text.len()));
    let p = c.call::<ProjectAdd>(ProjectAddParams { path: repo.to_string_lossy().into(), name: None }).await.unwrap();
    let id = c.call::<ThreadCreate>(create(Some(&p.project.id), Access::AcceptEdits, text)).await.unwrap().thread_id;
    ev.until_idle(&id).await;
    id
}

fn leftovers(home: &Path) {
    std::fs::write(home.join("engine.json.999999"), b"{").unwrap();
    std::fs::write(home.join("acp-agents.json.new"), b"[").unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn check_looks_and_repair_fixes_what_is_safe() {
    let mut h = Harness::new().await;
    let (c, _, _ev) = h.client().await;
    let home = h.home();
    leftovers(&home);
    std::fs::write(home.join("set-cache.json"), b"{ not json").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&home, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let run = c.call::<HealthCheckRun>(Empty {}).await.unwrap();
    let ids: Vec<&str> = run.checks.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(
        ids,
        ["engine", "live", "progress", "disk", "folder", "database", "files", "leftovers", "logs", "backups", "crashes", "agents", "reach", "terminal"]
    );
    let by = |r: &HealthRun, id: &str| r.checks.iter().find(|c| c.id == id).cloned().unwrap();
    assert_eq!(by(&run, "leftovers").level, HealthLevel::Warn);
    assert!(by(&run, "leftovers").fix.is_some());
    assert_eq!(by(&run, "files").level, HealthLevel::Fail);
    assert_eq!(by(&run, "database").level, HealthLevel::Ok);
    // A look changes nothing.
    assert!(home.join("engine.json.999999").exists() && home.join("set-cache.json").exists());
    #[cfg(unix)]
    assert_eq!(by(&run, "folder").level, HealthLevel::Warn);

    let run = c.call::<HealthRepair>(Empty {}).await.unwrap();
    assert_eq!(run.kind, HealthRunKind::Repair);
    assert_eq!(by(&run, "leftovers").level, HealthLevel::Fixed, "{:?}", by(&run, "leftovers"));
    assert_eq!(by(&run, "files").level, HealthLevel::Fixed, "{:?}", by(&run, "files"));
    assert!(!home.join("engine.json.999999").exists() && !home.join("acp-agents.json.new").exists());
    assert!(std::fs::read_dir(&home).unwrap().flatten().any(|e| e.file_name().to_string_lossy().starts_with("set-cache.json.damaged-")));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(by(&run, "folder").level, HealthLevel::Fixed);
        assert_eq!(std::fs::metadata(&home).unwrap().permissions().mode() & 0o777, 0o700);
    }
    // The engine's own engine.json is never a leftover.
    assert!(home.join("engine.json").exists());
    let st = c.call::<HealthGet>(Empty {}).await.unwrap();
    assert_eq!(st.last_run.unwrap().kind, HealthRunKind::Repair);
    // Repair is a person's: it is not in Done by itself.
    assert!(st.did.is_empty());
    h.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn repair_by_itself_does_only_safe_fixes_within_its_limits_and_lists_them() {
    let mut h = Harness::new().await;
    let (c, _, mut ev) = h.client().await;
    let home = h.home();
    let engine = h.engine().engine.clone();

    // Off: it looks and changes nothing.
    let st = c.call::<HealthSet>(HealthSetParams { self_repair: false }).await.unwrap();
    assert!(!st.self_repair);
    leftovers(&home);
    engine.health_by_itself().await;
    assert!(home.join("engine.json.999999").exists());
    assert!(c.call::<HealthGet>(Empty {}).await.unwrap().did.is_empty());

    // On: it fixes, says so in an event, and keeps it in Done by itself.
    c.call::<HealthSet>(HealthSetParams { self_repair: true }).await.unwrap();
    std::fs::write(home.join("set-cache.json"), b"{ not json").unwrap();
    let run = engine.health_by_itself().await;
    assert_eq!(run.kind, HealthRunKind::ByItself);
    assert!(!home.join("engine.json.999999").exists());
    let evs = ev.until(|e| matches!(e, Event::HealthDid(_))).await;
    let Some(Event::HealthDid(d)) = evs.last() else { unreachable!() };
    assert!(d.entries.iter().any(|e| e.check == "leftovers" && e.outcome == DidOutcome::Done), "{d:?}");
    let st = c.call::<HealthGet>(Empty {}).await.unwrap();
    assert!(st.did.iter().any(|e| e.check == "files"), "{:?}", st.did);
    assert!(st.last_look.is_some());
    // What it never touches: agents (it does not look for them again) and her shell files.
    assert!(!st.did.iter().any(|e| e.check == "agents" || e.check == "terminal"));

    // Within the hour it does not try the same check again.
    leftovers(&home);
    engine.health_by_itself().await;
    assert!(home.join("engine.json.999999").exists(), "tried again within the hour");
    // A person's Repair still fixes it, and clears the limits.
    c.call::<HealthRepair>(Empty {}).await.unwrap();
    assert!(!home.join("engine.json.999999").exists());
    // Kept across a restart.
    let kept: serde_json::Value = serde_json::from_slice(&std::fs::read(home.join("health.json")).unwrap()).unwrap();
    assert!(kept["did"].as_array().unwrap().len() >= 2);
    h.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_backup_restores_its_threads_and_settings_after_a_restart_and_keeps_what_was_there() {
    let mut h = Harness::new().await;
    let home = h.home();
    let (c, _, mut ev) = h.client().await;
    let kept_thread = thread_in(&h, &c, &mut ev, "the thread the backup keeps").await;
    c.call::<SettingsSet>(SettingsSetParams { machine_name: Some("Before".into()), ..Default::default() }).await.unwrap();
    let b = c.call::<BackupMake>(Empty {}).await.unwrap();
    assert_eq!(b.why, BackupWhy::Hand);
    assert_eq!((b.counts.projects, b.counts.threads), (1, 1));
    assert!(b.counts.messages >= 2, "{b:?}");
    // What is never in a backup.
    let db = rusqlite::Connection::open(home.join("backups").join(&b.id)).unwrap();
    let n = |q: &str| db.query_row(q, [], |r| r.get::<_, i64>(0)).unwrap();
    assert_eq!(n("SELECT count(*) FROM devices"), 0);
    assert_eq!(n("SELECT count(*) FROM meta WHERE key <> 'settings'"), 0);
    drop(db);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let m = std::fs::metadata(home.join("backups").join(&b.id)).unwrap().permissions().mode();
        assert_eq!(m & 0o077, 0, "a backup is this user's alone");
    }

    // Later: another thread, the first deleted, the name changed.
    let later = thread_in(&h, &c, &mut ev, "a thread made after the backup").await;
    c.call::<ThreadDelete>(IdParams { id: kept_thread.clone() }).await.unwrap();
    c.call::<SettingsSet>(SettingsSetParams { machine_name: Some("After".into()), ..Default::default() }).await.unwrap();

    let look = c.call::<BackupLookGet>(IdParams { id: b.id.clone() }).await.unwrap();
    assert_eq!((look.now.projects, look.now.threads), (2, 1));
    assert!(look.kept_as.ends_with("-before-restore.lumenbackup"));
    assert!(c.call::<BackupLookGet>(IdParams { id: "../lumen-next.db".into() }).await.is_err());

    c.call::<BackupRestore>(IdParams { id: b.id.clone() }).await.unwrap();
    assert!(h.engine().engine.health_rt().restart_asked());
    let before = c.call::<HealthGet>(Empty {}).await.unwrap().backups;
    assert!(before.iter().any(|x| x.why == BackupWhy::BeforeRestore && x.counts.threads == 1));
    drop(c);
    h.shutdown().await;

    let running = engine_at(&home).await;
    let opts = lumen_client::Options { home: Some(home.clone()), client_name: "test".into(), ..Default::default() };
    let (c, snap, _rx) = lumen_client::Client::connect(opts).await.unwrap();
    let ids: Vec<&str> = snap.threads.iter().map(|t| t.id.as_str()).collect();
    assert!(ids.contains(&kept_thread.as_str()) && !ids.contains(&later.as_str()), "{ids:?}");
    let d = c.open_thread(&kept_thread).await.unwrap();
    assert!(d.entries.iter().any(|e| matches!(e, Entry::User(u) if u.text == "the thread the backup keeps")));
    let s = c.call::<SettingsGet>(Empty {}).await.unwrap();
    assert_eq!(s.settings.machine_name.as_deref(), Some("Before"));
    // The note is gone: a second start does not restore again.
    assert!(!home.join("backup-next-start.json").exists());
    drop(c);
    running.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn reset_workspace_asks_twice_and_empties_projects_and_threads_only() {
    let mut h = Harness::new().await;
    let home = h.home();
    let (c, _, mut ev) = h.client().await;
    thread_in(&h, &c, &mut ev, "a thread the reset takes").await;
    c.call::<SettingsSet>(SettingsSetParams { machine_name: Some("Kept".into()), ..Default::default() }).await.unwrap();
    assert!(c.call::<BackupReset>(BackupResetParams { sure: false }).await.is_err());
    assert!(!h.engine().engine.health_rt().restart_asked());
    c.call::<BackupReset>(BackupResetParams { sure: true }).await.unwrap();
    assert!(h.engine().engine.health_rt().restart_asked());
    drop(c);
    h.shutdown().await;
    let running = engine_at(&home).await;
    let opts = lumen_client::Options { home: Some(home.clone()), client_name: "test".into(), ..Default::default() };
    let (c, snap, _rx) = lumen_client::Client::connect(opts).await.unwrap();
    assert!(snap.threads.is_empty() && snap.projects.is_empty());
    assert_eq!(c.call::<SettingsGet>(Empty {}).await.unwrap().settings.machine_name.as_deref(), Some("Kept"));
    let st = c.call::<HealthGet>(Empty {}).await.unwrap();
    assert!(st.backups.iter().any(|b| b.why == BackupWhy::BeforeReset && b.counts.threads == 1));
    drop(c);
    running.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_backup_is_saved_where_she_chose_and_brought_back_as_a_copy() {
    let mut h = Harness::new().await;
    let (c, _, mut ev) = h.client().await;
    thread_in(&h, &c, &mut ev, "one thread to keep").await;
    let b = c.call::<BackupMake>(Empty {}).await.unwrap();
    let out = h.tmp.path().join("Documents");
    std::fs::create_dir_all(&out).unwrap();
    let saved = c.call::<BackupSave>(BackupSaveParams { id: b.id.clone(), folder: out.to_string_lossy().into() }).await.unwrap();
    assert!(Path::new(&saved.path).is_file());
    let again = c.call::<BackupSave>(BackupSaveParams { id: b.id.clone(), folder: out.to_string_lossy().into() }).await.unwrap();
    assert_ne!(saved.path, again.path, "never over a file that is there");
    let k = c.call::<BackupImport>(BackupImportParams { path: saved.path.clone() }).await.unwrap();
    assert_eq!(k.why, BackupWhy::Kept);
    assert_eq!(k.counts.threads, 1);
    assert!(Path::new(&saved.path).is_file(), "the file she picked is left");
    let not = h.tmp.path().join("not-a-backup.lumenbackup");
    std::fs::write(&not, b"hello").unwrap();
    assert!(c.call::<BackupImport>(BackupImportParams { path: not.to_string_lossy().into() }).await.is_err());
    h.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_diagnostics_file_holds_no_secret_path_name_or_thread_unless_ticked() {
    let mut h = Harness::new().await;
    let home = h.home();
    let (c, _, mut ev) = h.client().await;
    thread_in(&h, &c, &mut ev, "Rewrite the billing service for Acme").await;
    c.call::<SettingsSet>(SettingsSetParams { machine_name: Some("Studio Mac".into()), ..Default::default() }).await.unwrap();
    // Her home folder as the engine reads it: USERPROFILE on Windows, HOME elsewhere.
    let person = std::env::var(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).unwrap_or_else(|_| "/home/user".into());
    std::fs::write(
        home.join("engine.log"),
        format!(
            "lumen-engine: listening\nlumen-engine: relay token=sk-ant-api03-abcdefghijklmnopqrst for sam@example.com\n\
             lumen-engine: opened {person}/work/acme-billing on Studio Mac\nlumen-engine: Rewrite the billing service for Acme ended\n\
             lumen-engine: pair link lumen://pair?c=SECRET1234&h=x\n"
        ),
    )
    .unwrap();
    let r = c.call::<HealthReportGet>(HealthReportParams { log: true, paths: false, names: false }).await.unwrap();
    for bad in ["sk-ant", "sam@example", "acme-billing", "Studio Mac", "Rewrite the billing", "SECRET1234", person.as_str()] {
        assert!(!r.text.contains(bad), "{bad:?} in the report:\n{}", r.text);
    }
    assert!(r.text.contains("Check Lumen") && r.text.contains("lumen-engine: listening"), "{}", r.text);
    assert!(r.name.starts_with("lumen-diagnostics-") && r.name.ends_with(".txt"));
    let token = h.engine().engine.token().to_string();
    assert!(!r.text.contains(&token));
    // Without the log, no line of it; with names and paths ticked in, they are there, and a thread's words still not.
    let r = c.call::<HealthReportGet>(HealthReportParams { log: false, paths: false, names: false }).await.unwrap();
    assert!(!r.text.contains("listening"));
    let r = c.call::<HealthReportGet>(HealthReportParams { log: true, paths: true, names: true }).await.unwrap();
    assert!(r.text.contains("Studio Mac") && r.text.contains("~/work/acme-billing"), "{}", r.text);
    assert!(!r.text.contains("Rewrite the billing") && !r.text.contains("sk-ant"));
    h.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_restart_is_asked_and_crash_records_are_listed_and_cleared() {
    let mut h = Harness::new().await;
    let (c, _, _ev) = h.client().await;
    let home = h.home();
    lumen_engine::setup::crash::write(&home.join("crashes"), "called unwrap on a None value", Some("src/run.rs:12".into())).unwrap();
    let st = c.call::<HealthGet>(Empty {}).await.unwrap();
    assert_eq!(st.crashes.len(), 1);
    assert!(st.cli.is_some(), "the computer's own app sees the command's state");
    let run = c.call::<HealthCheckRun>(Empty {}).await.unwrap();
    assert_eq!(run.checks.iter().find(|c| c.id == "crashes").unwrap().level, HealthLevel::Warn);
    assert!(c.call::<HealthClearCrashes>(Empty {}).await.unwrap().crashes.is_empty());
    assert!(!h.engine().engine.health_rt().restart_asked());
    c.call::<EngineRestart>(Empty {}).await.unwrap();
    assert!(h.engine().engine.health_rt().restart_asked());
    h.shutdown().await;
}

// ---------------------------------------------------------------------------------------------
// The command, as the engine's own program

#[cfg(unix)]
fn lumen(home: &Path, person: &Path, args: &[&str]) -> (bool, String, String) {
    let tmp = person.join(".lumen-test-bin");
    std::fs::create_dir_all(&tmp).unwrap();
    let link = tmp.join("lumen");
    if !link.exists() {
        std::os::unix::fs::symlink(env!("CARGO_BIN_EXE_lumen-engine"), &link).unwrap();
    }
    let out = std::process::Command::new(&link)
        .args(["--home", &home.to_string_lossy()])
        .args(args)
        .env("HOME", person)
        .env_remove("LUMEN_NEXT_THREAD")
        .env_remove("ZDOTDIR")
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap();
    (out.status.success(), String::from_utf8_lossy(&out.stdout).into_owned(), String::from_utf8_lossy(&out.stderr).into_owned())
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_lumen_command_speaks_to_this_computers_engine() {
    let mut h = Harness::new().await;
    let home = h.home();
    let person = h.tmp.path().join("person");
    std::fs::create_dir_all(&person).unwrap();
    let (c, _, mut ev) = h.client().await;
    thread_in(&h, &c, &mut ev, "Tidy the README").await;
    let (home2, person2) = (home.clone(), person.clone());
    let run = move |a: Vec<&'static str>| {
        let (h, p) = (home2.clone(), person2.clone());
        async move { tokio::task::spawn_blocking(move || lumen(&h, &p, &a)).await.unwrap() }
    };
    let (ok, out, err) = run(vec!["status"]).await;
    assert!(ok && out.contains("Lumen Next on") && out.contains("1 threads"), "{out}{err}");
    let (ok, out, _) = run(vec!["list"]).await;
    assert!(ok && out.contains("Tidy the README"), "{out}");
    let (ok, out, _) = run(vec!["show", "tidy"]).await;
    assert!(ok && out.contains("You: Tidy the README"), "{out}");
    let (ok, out, _) = run(vec!["check"]).await;
    assert!(ok && out.contains("Disk space") && out.contains("Leftover files"), "{out}");
    let (ok, out, _) = run(vec!["settings", "machine-name=Desk"]).await;
    assert!(ok && out.contains("machineName=\"Desk\""), "{out}");
    let (ok, out, _) = run(vec!["backup", "now"]).await;
    assert!(ok && out.starts_with("Made lumen-"), "{out}");
    let (ok, out, _) = run(vec!["report"]).await;
    assert!(ok && out.starts_with("Lumen Next: diagnostics") && out.contains("Left out:"), "{out}");
    let (ok, _, err) = run(vec!["frobnicate"]).await;
    assert!(!ok && err.contains("no command"), "{err}");
    // Who reaches this computer: never changed by an agent.
    let out = std::process::Command::new(person.join(".lumen-test-bin/lumen"))
        .args(["--home", &home.to_string_lossy(), "devices", "remove", "Fold"])
        .env("LUMEN_NEXT_THREAD", "t-1")
        .output()
        .unwrap();
    assert!(!out.status.success() && String::from_utf8_lossy(&out.stderr).contains("not by an agent"));
    // PATH, with the test's home and its own shell files.
    std::fs::write(person.join(".bashrc"), "# hers\n").unwrap();
    std::fs::write(person.join(".zshrc"), "# hers\n").unwrap();
    let (ok, out, err) = run(vec!["path"]).await;
    assert!(ok, "{out}{err}");
    assert!(std::fs::symlink_metadata(person.join(".local/bin/lumen")).unwrap().file_type().is_symlink());
    let (ok, _, _) = run(vec!["path", "--remove"]).await;
    assert!(ok && std::fs::symlink_metadata(person.join(".local/bin/lumen")).is_err());
    for f in [".bashrc", ".zshrc"] {
        let t = std::fs::read_to_string(person.join(f)).unwrap();
        assert!(t == "# hers\n", "{f}: {t:?}");
    }
    drop(c);
    h.shutdown().await;
    // With no engine: check and repair on the files alone.
    let (ok, out, _) = run(vec!["check"]).await;
    assert!(ok && out.contains("isn't running") && out.contains("Lumen's folder"), "{out}");
    let (ok, _, err) = run(vec!["status"]).await;
    assert!(!ok && err.contains("isn't running"), "{err}");
}
