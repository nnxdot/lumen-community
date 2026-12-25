//! Pure fixtures, no HTTP, shell, environment lookup or key store.
use super::{
    api::{Provider::*, Read},
    desktop::{Action, Credential},
    rows::page,
};
use serde_json::{Value, json};

const CLOUD: &str = "12345678-1234-1234-1234-123456789abc";

fn browse(project: &str, pulls: bool) -> Read {
    Read { section: None, project: project.into(), pulls, search: "fix & test".into(), number: None, cursor: None }
}

fn inspect(project: &str, pulls: bool) -> Read {
    Read { search: String::new(), number: Some(7), ..browse(project, pulls) }
}

#[test]
fn gitlab_nested_project_uses_iid_for_both_types() {
    for (pulls, kind) in [(true, "merge_requests"), (false, "issues")] {
        let list = browse("org/sub/repo", pulls).plan(Gitlab, "").unwrap();
        assert_eq!(list.url.host_str(), Some("gitlab.com"));
        assert_eq!(list.url.path(), format!("/api/v4/projects/org%2Fsub%2Frepo/{kind}"));
        assert!(list.url.query_pairs().any(|(k, v)| k == "search" && v == "fix & test"));
        let value = json!({"id":99,"iid":7,"title":"T","author":{"username":"a","email":"omit"},"description":"D"});
        let result = page(&list, &json!([value]), true).unwrap();
        assert_eq!(result["rows"][0]["number"], 7);
        assert_eq!(result["rows"][0]["description"], "");
        assert!(!result.to_string().contains("omit"));
        let detail = inspect("org/sub/repo", pulls).plan(Gitlab, "").unwrap();
        assert!(detail.url.path().ends_with(&format!("{kind}/7")));
        assert_eq!(page(&detail, &value, false).unwrap()["rows"][0]["description"], "D");
    }
}

#[test]
fn gitea_filters_issue_index_and_fetches_correct_resource() {
    for kind in ["issues", "pulls"] {
        let list = browse("o/r", kind == "pulls").plan(Gitea, "").unwrap();
        assert_eq!(list.url.host_str(), Some("gitea.com"));
        assert_eq!(list.url.path(), "/api/v1/repos/o/r/issues");
        assert!(list.url.query_pairs().any(|(k, v)| k == "type" && v == kind));
        assert!(list.url.query_pairs().any(|(k, v)| k == "q" && v == "fix & test"));
        let mut value = json!({"number":7,"title":"T","user":{"login":"a"},"body":"text","state":"open"});
        if kind == "pulls" {
            value["pull_request"] = json!({"merged":true});
            let issue = inspect("o/r", false).plan(Gitea, "").unwrap();
            assert_eq!(page(&issue, &value, false), Err("unavailable"));
        }
        let expected = if kind == "pulls" { "merged" } else { "open" };
        assert_eq!(page(&list, &json!([value]), false).unwrap()["rows"][0]["state"], expected);
        let detail = inspect("o/r", kind == "pulls").plan(Gitea, "").unwrap();
        assert_eq!(detail.url.path(), format!("/api/v1/repos/o/r/{kind}/7"));
        assert_eq!(page(&detail, &value, false).unwrap()["rows"][0]["description"], "text");
    }
}

#[test]
fn bitbucket_ignores_returned_url_and_limits_query() {
    let list = browse("org/repo", true).plan(Bitbucket, "").unwrap();
    assert_eq!(list.url.host_str(), Some("api.bitbucket.org"));
    assert!(list.url.query_pairs().any(|(k, v)| k == "q" && v == "title ~ \"fix & test\""));
    let value = json!({"id":7,"title":"T","source":{"branch":{"name":"topic"}},"author":{"display_name":"a"}});
    let result = page(&list, &json!({"values":[value],"next":"https://ignored.invalid/"}), false).unwrap();
    assert_eq!(result["next"], "2");
    assert!(!result.to_string().contains("ignored"));
    let detail = inspect("org/repo", true).plan(Bitbucket, "").unwrap();
    assert_eq!(detail.url.path(), "/2.0/repositories/org/repo/pullrequests/7");
    assert_eq!(page(&detail, &value, false).unwrap()["rows"][0]["source"], "topic");
    assert!(browse("org/repo", false).plan(Bitbucket, "").is_err());
}

#[test]
fn linear_variables_and_partial_error_handling() {
    let list = browse("ABC", false).plan(Linear, "").unwrap();
    assert_eq!(list.url.as_str(), "https://api.linear.app/graphql");
    let body = list.body.as_ref().unwrap();
    assert_eq!(body["variables"]["filter"]["title"]["containsIgnoreCase"], "fix & test");
    assert_eq!(body["variables"]["filter"]["team"]["key"]["eq"], "ABC");
    assert!(!body["query"].as_str().unwrap().contains("fix & test"));
    let mut data = json!({"data":{"issues":{"nodes":[{"identifier":"ABC-7","number":7,"title":"T","description":"D"}],
        "pageInfo":{"hasNextPage":true,"endCursor":"opaque"}}}});
    assert_eq!(page(&list, &data, false).unwrap()["next"], "opaque");
    let detail = inspect("ABC", false).plan(Linear, "").unwrap();
    assert_eq!(detail.body.as_ref().unwrap()["variables"]["filter"]["number"]["eq"], 7);
    assert_eq!(page(&detail, &data, false).unwrap()["rows"][0]["description"], "D");
    data["errors"] = json!([{"message":"omit"}]);
    assert_eq!(page(&list, &data, false), Err("graphql"));
}

#[test]
fn jira_scoped_search_and_plain_adf() {
    let list = browse("ABC", false).plan(Jira, CLOUD).unwrap();
    assert_eq!(list.url.as_str(), format!("https://api.atlassian.com/ex/jira/{CLOUD}/rest/api/3/search/jql"));
    assert_eq!(
        list.body.as_ref().unwrap()["jql"],
        "project = \"ABC\" AND summary ~ \"fix & test\" ORDER BY updated DESC"
    );
    let data = json!({"nextPageToken":"opaque","issues":[{"key":"ABC-7","fields":{"summary":"T","description":{
        "type":"doc","content":[{"type":"paragraph","content":[{"type":"text","text":"one"},{"type":"hardBreak"},
            {"type":"text","text":"two"},{"type":"media","attrs":{"url":"omit"}}]}]}}}]});
    assert_eq!(page(&list, &data, false).unwrap()["next"], "opaque");
    let detail = inspect("ABC", false).plan(Jira, CLOUD).unwrap();
    assert_eq!(detail.body.as_ref().unwrap()["jql"], "project = \"ABC\" AND key = \"ABC-7\" ORDER BY updated DESC");
    assert_eq!(page(&detail, &data, false).unwrap()["rows"][0]["description"], "one\ntwo");
    assert!(page(&inspect("OTHER", false).plan(Jira, CLOUD).unwrap(), &data, false).is_err());
}

#[test]
fn no_arbitrary_host_path_query_or_header() {
    for project in ["../repo", "org/..", "o/%2e%2e/r", "o/r?x", "https://host", "a/b\r\n"] {
        assert!(browse(project, false).plan(Gitlab, "").is_err());
    }
    assert!(browse("ABC", false).plan(Jira, "../").is_err());
    assert!(browse("ABC OR xyz", false).plan(Jira, CLOUD).is_err());
    assert!(browse("ABC", true).plan(Linear, "").is_err());
    for (provider, project, cloud) in [(Jira, "ABC", CLOUD), (Bitbucket, "org/repo", "")] {
        let mut read = browse(project, provider == Bitbucket);
        read.search = "x\" OR other".into();
        assert!(read.plan(provider, cloud).is_err());
    }
    let malformed = json!({"action":"forget","provider":"gitlab","cloud":"","host":"other.invalid"});
    assert!(serde_json::from_value::<Action>(malformed).is_err());
    assert!(Credential { email: String::new(), token: "\n".into() }.validate(Gitlab).is_err());
    assert!(Gitlab.account(CLOUD).is_err());
    assert_ne!(Jira.account(CLOUD).unwrap(), Bitbucket.account("").unwrap());
    assert_eq!(page(&browse("o/r", false).plan(Gitlab, "").unwrap(), &Value::Null, false), Err("response"));
}

#[test]
fn additional_reads_are_bound_to_an_item_and_return_only_visible_text() {
    use super::api::Section::*;
    for (provider, project, cloud, path) in [
        (Gitlab, "o/r", "", "/merge_requests/7/notes"),
        (Gitea, "o/r", "", "/issues/7/comments"),
        (Bitbucket, "o/r", "", "/pullrequests/7/comments"),
        (Jira, "ENG", CLOUD, "/issue/ENG-7/comment"),
        (Linear, "ENG", "", "/graphql"),
    ] {
        let mut read = inspect(project, !matches!(provider, Jira | Linear));
        read.section = Some(Comments);
        let plan = read.plan(provider, cloud).unwrap();
        assert!(plan.url.path().ends_with(path));
        let data = match provider {
            Jira => json!({"comments":[{"body":{"type":"text","text":"hi"}}]}),
            Linear => {
                json!({"data":{"issues":{"nodes":[{"identifier":"ENG-7","comments":{"nodes":[{"body":"hi"}]}}]}}})
            }
            Bitbucket => json!({"values":[{"content":{"raw":"hi"}}]}),
            _ => json!([{"body":"hi","url":"omit"}]),
        };
        let shown = page(&plan, &data, false).unwrap();
        assert_eq!(shown["entries"][0]["body"], "hi");
        assert!(!shown.to_string().contains("omit"));
        read.section = Some(Files);
        assert_eq!(read.plan(provider, cloud).is_ok(), matches!(provider, Gitlab | Gitea));
        read.number = None;
        assert!(read.plan(provider, cloud).is_err());
    }
}
