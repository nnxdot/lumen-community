//! One GitHub connection page. No --paginate, growing prefixes, or comment bodies.
//! Only Review needs review requests and individual failing checks.
use super::*;

pub(crate) enum List {
    Pr(PrListState),
    Issue(PrListState),
    Overview,
    Board(bool),
}

const FIELDS: &str = "number title state author{login} updatedAt url comments{totalCount} labels(first:12){nodes{name color}}";
const PR: &str = "isDraft headRefName baseRefName reviewDecision additions deletions";
const HEALTH: &str = "defaultBranchRef{name target{... on Commit{statusCheckRollup{state}}}}";
const CHECKS: &str =
    "contexts(first:20){nodes{ ... on CheckRun{name status conclusion detailsUrl} ... on StatusContext{context state targetUrl} }}";
const REQUESTS: &str = "reviewRequests(first:20){nodes{requestedReviewer{... on User{login}}}}";

pub(crate) fn query(repo: &str, list: List, limit: u32, after: Option<&str>, login: Option<&str>) -> ApiResult<Vec<String>> {
    if !(1..=100).contains(&limit) || after.is_some_and(|s| s.is_empty() || s.len() > 1024 || s.contains('\0')) {
        return Err(ApiError::bad("invalid GitHub page"));
    }
    let (owner, name) = repo.split_once('/').ok_or_else(|| ApiError::bad("invalid repository"))?;
    let board = matches!(list, List::Overview | List::Board(_));
    let mut fields = String::new();
    let mut vars = String::from("$owner:String!, $name:String!, $first:Int!, $after:String");
    let mut args = ["api", "graphql", "-f", &format!("owner={owner}"), "-f", &format!("name={name}"), "-F", &format!("first={limit}")]
        .map(String::from)
        .to_vec();
    if let Some(cursor) = after {
        args.extend(["-f".into(), format!("after={cursor}")]);
    }
    if matches!(list, List::Overview) {
        fields.push_str(HEALTH);
    }
    if !matches!(list, List::Issue(_) | List::Board(false)) {
        let states = match list {
            List::Pr(PrListState::Done) => "CLOSED,MERGED",
            List::Pr(PrListState::Closed) => "CLOSED",
            List::Pr(PrListState::Merged) => "MERGED",
            List::Pr(PrListState::All) => "OPEN,CLOSED,MERGED",
            _ => "OPEN",
        };
        let (requests, checks) = if board { (REQUESTS, CHECKS) } else { ("", "") };
        fields.push_str(&format!(
            " pullRequests(first:$first, after:$after, states:[{states}], orderBy:{{field:CREATED_AT,direction:DESC}}){{
            pageInfo{{hasNextPage endCursor}} nodes{{ {FIELDS} {PR} {requests}
            commits(last:1){{nodes{{commit{{statusCheckRollup{{state {checks}}}}}}}}} }} }}"
        ));
    }
    if !matches!(list, List::Pr(_) | List::Board(true)) {
        let states = match list {
            List::Issue(PrListState::Closed | PrListState::Merged | PrListState::Done) => "CLOSED",
            List::Issue(PrListState::All) => "OPEN,CLOSED",
            _ => "OPEN",
        };
        let filter = if board {
            let login = login.filter(|v| !v.is_empty()).ok_or_else(|| conflict("GitHub login missing"))?;
            vars.push_str(", $login:String!");
            args.extend(["-f".into(), format!("login={login}")]);
            ", filterBy:{assignee:$login}"
        } else {
            ""
        };
        fields.push_str(&format!(
            " issues(first:$first, after:$after, states:[{states}]{filter}, orderBy:{{field:CREATED_AT,direction:DESC}}){{
            pageInfo{{hasNextPage endCursor}} nodes{{ {FIELDS} }} }}"
        ));
    }
    args.extend(["-f".into(), format!("query=query({vars}){{repository(owner:$owner,name:$name){{{fields}}}}}")]);
    Ok(args)
}

pub(crate) fn page(v: &Value, prs: bool, limit: u32) -> ApiResult<(&[Value], Option<String>)> {
    let c = &v["data"]["repository"][if prs { "pullRequests" } else { "issues" }];
    let nodes = c["nodes"].as_array().filter(|a| a.len() <= limit as usize).ok_or_else(|| conflict("invalid GitHub list"))?;
    let info = &c["pageInfo"];
    let next = match info["hasNextPage"].as_bool() {
        Some(true) => {
            Some(info["endCursor"].as_str().filter(|s| !s.is_empty()).ok_or_else(|| conflict("missing GitHub cursor"))?.to_owned())
        }
        Some(false) => None,
        None => return Err(conflict("invalid GitHub page info")),
    };
    Ok((nodes, next))
}

pub(crate) fn rollup(v: &Value) -> &Value {
    &v["commits"]["nodes"][0]["commit"]["statusCheckRollup"]
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn one_filtered_connection_at_a_time() {
        let args = query("a/b", List::Pr(PrListState::Done), 20, Some("abc=="), None).unwrap();
        let q = args.last().unwrap();
        assert!(q.contains("states:[CLOSED,MERGED]") && !q.contains(" issues("));
        assert!(args.iter().any(|a| a == "after=abc=="));
        assert!(args.iter().any(|a| a == "first=20"));
        assert!(!q.contains("body") && !q.contains("contexts("));
        let args = query("a/b", List::Board(false), 20, Some("x"), Some("sam")).unwrap();
        let q = args.last().unwrap();
        assert!(q.contains("assignee:$login") && !q.contains("pullRequests") && !q.contains("defaultBranchRef"));
        assert!(query("a/b", List::Overview, 0, None, None).is_err());
        assert!(query("a/b", List::Board(true), 101, None, None).is_err());
        let v = json!({"data":{"repository":{"issues":{"nodes":[{}],"pageInfo":{"hasNextPage":false,"endCursor":"last"}}}}});
        assert_eq!(page(&v, false, 1).unwrap().1, None);
        assert!(page(&v, true, 1).is_err());
    }
}
