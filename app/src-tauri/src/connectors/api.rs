//! Fixed read operations. No supplied hosts, query languages, continuation URLs or provider-supplied paths.
use reqwest::Url;
use serde::Deserialize;
use serde_json::{Value, json};

pub const LIMIT: usize = 25;

#[derive(Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Provider {
    Gitlab,
    Gitea,
    Bitbucket,
    Linear,
    Jira,
}

impl Provider {
    fn host(self) -> &'static str {
        match self {
            Self::Gitlab => "gitlab.com",
            Self::Gitea => "gitea.com",
            Self::Bitbucket => "api.bitbucket.org",
            Self::Linear => "api.linear.app",
            Self::Jira => "api.atlassian.com",
        }
    }

    pub fn account(self, cloud: &str) -> Result<String, &'static str> {
        if self == Self::Jira {
            if cloud.len() != 36
                || !cloud.bytes().enumerate().all(|(i, b)| match i {
                    8 | 13 | 18 | 23 => b == b'-',
                    _ => b.is_ascii_hexdigit(),
                })
            {
                return Err("cloud");
            }
            Ok(format!("{}/{}", self.host(), cloud.to_ascii_lowercase()))
        } else if cloud.is_empty() {
            Ok(self.host().into())
        } else {
            Err("invalid")
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Read {
    pub section: Option<Section>,
    pub project: String,
    pub pulls: bool,
    pub search: String,
    pub cursor: Option<String>,
    pub number: Option<u32>,
}

#[derive(Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Section {
    Comments,
    Files,
}

pub struct Plan {
    pub section: Option<Section>,
    pub provider: Provider,
    pub pulls: bool,
    pub url: Url,
    pub body: Option<Value>,
    pub number: Option<u32>,
    pub project: String,
    pub page: u32,
}

fn repository(path: &str, nested: bool) -> bool {
    let n = path.split('/').count();
    (n == 2 || nested && n > 2)
        && path.split('/').all(|s| {
            !matches!(s, "" | "." | "..") && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        })
}

impl Read {
    pub fn plan(&self, provider: Provider, cloud: &str) -> Result<Plan, &'static str> {
        use Provider::*;
        provider.account(cloud)?;
        let p = self.project.as_str();
        let q = self.search.as_str();
        if p.is_empty()
            || p.len() > 255
            || q.chars().count() > 120
            || q.chars().any(char::is_control)
            || self.number == Some(0)
            || self.number.is_some() && (!q.is_empty() || self.cursor.is_some())
            || self.cursor.as_ref().is_some_and(|s| s.is_empty() || s.len() > 4096 || s.chars().any(char::is_control))
        {
            return Err("invalid");
        }
        let tracker = matches!(provider, Linear | Jira);
        if tracker {
            if self.pulls
                || !p.as_bytes()[0].is_ascii_alphabetic()
                || !p.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
            {
                return Err("project");
            }
        } else if !repository(p, provider == Gitlab) || provider == Bitbucket && !self.pulls {
            return Err("project");
        }
        let page = if tracker {
            1
        } else {
            self.cursor
                .as_deref()
                .unwrap_or("1")
                .parse::<u32>()
                .ok()
                .filter(|n| (1..=10000).contains(n))
                .ok_or("invalid")?
        };
        let mut url = Url::parse(&format!("https://{}", provider.host())).map_err(|_| "invalid")?;
        let mut body = None;
        let limit = LIMIT.to_string();
        let path = match provider {
            Gitlab => {
                let kind = if self.pulls { "merge_requests" } else { "issues" };
                if self.number.is_none() {
                    url.query_pairs_mut()
                        .append_pair("scope", "all")
                        .append_pair("order_by", "updated_at")
                        .append_pair("per_page", &limit);
                    if !q.is_empty() {
                        url.query_pairs_mut().append_pair("search", q);
                    }
                }
                format!("/api/v4/projects/{}/{}", p.replace('/', "%2F"), kind)
            }
            Gitea => {
                if self.number.is_none() {
                    url.query_pairs_mut()
                        .append_pair("type", if self.pulls { "pulls" } else { "issues" })
                        .append_pair("state", "all")
                        .append_pair("limit", &limit);
                    if !q.is_empty() {
                        url.query_pairs_mut().append_pair("q", q);
                    }
                }
                let kind = if self.pulls && self.number.is_some() { "pulls" } else { "issues" };
                format!("/api/v1/repos/{p}/{kind}")
            }
            Bitbucket => {
                if self.number.is_none() {
                    url.query_pairs_mut()
                        .append_pair("pagelen", &limit)
                        .append_pair("state", "OPEN")
                        .append_pair("sort", "-updated_on");
                    if !q.is_empty() {
                        if q.contains(['"', '\\']) {
                            return Err("query");
                        }
                        url.query_pairs_mut().append_pair("q", &format!("title ~ \"{q}\""));
                    }
                }
                format!("/2.0/repositories/{p}/pullrequests")
            }
            Linear => {
                let mut filter = json!({"team":{"key":{"eq":p}}});
                if !q.is_empty() {
                    filter["title"] = json!({"containsIgnoreCase":q});
                }
                if let Some(n) = self.number {
                    filter["number"] = json!({"eq":n});
                }
                body = Some(json!({
                    "query": "query Review($filter: IssueFilter!, $after: String, $first: Int!, $detail: Boolean!) {
                        issues(filter: $filter, after: $after, first: $first, orderBy: updatedAt) {
                            nodes { number identifier title state { name } assignee { name } updatedAt description @include(if: $detail) }
                            pageInfo { hasNextPage endCursor }
                        }
                    }",
                    "variables": {"filter":filter,"after":self.cursor,"first":LIMIT,"detail":self.number.is_some()}
                }));
                "/graphql".into()
            }
            Jira => {
                let mut jql = format!("project = \"{p}\"");
                let mut fields = vec!["summary", "status", "assignee", "updated"];
                if let Some(n) = self.number {
                    jql.push_str(&format!(" AND key = \"{p}-{n}\""));
                    fields.push("description");
                } else if !q.is_empty() {
                    if q.contains(['"', '\\']) {
                        return Err("query");
                    }
                    jql.push_str(&format!(" AND summary ~ \"{q}\""));
                }
                jql.push_str(" ORDER BY updated DESC");
                let mut params = json!({"jql":jql,"maxResults":LIMIT,"fields":fields});
                if let Some(cursor) = &self.cursor {
                    params["nextPageToken"] = json!(cursor);
                }
                body = Some(params);
                format!("/ex/jira/{cloud}/rest/api/3/search/jql")
            }
        };
        if !tracker && let Some(n) = self.number {
            url.set_path(&format!("{path}/{n}"));
        } else {
            url.set_path(&path);
            if !tracker {
                url.query_pairs_mut().append_pair("page", &page.to_string());
            }
        }
        if let Some(section) = self.section {
            let n = self.number.ok_or("invalid")?;
            url.set_query(None);
            body = None;
            let route = match (provider, section) {
                (Gitlab, Section::Comments) => {
                    url.query_pairs_mut().append_pair("per_page", &limit).append_pair("sort", "desc");
                    format!("{path}/{n}/notes")
                }
                (Gitlab, Section::Files) if self.pulls => {
                    url.query_pairs_mut().append_pair("per_page", &limit);
                    format!("{path}/{n}/diffs")
                }
                (Gitea, Section::Comments) => {
                    url.query_pairs_mut().append_pair("limit", &limit);
                    format!("/api/v1/repos/{p}/issues/{n}/comments")
                }
                (Gitea, Section::Files) if self.pulls => {
                    url.query_pairs_mut().append_pair("limit", &limit);
                    format!("{path}/{n}/files")
                }
                (Bitbucket, Section::Comments) => {
                    url.query_pairs_mut().append_pair("pagelen", &limit);
                    format!("{path}/{n}/comments")
                }
                (Jira, Section::Comments) => {
                    url.query_pairs_mut().append_pair("maxResults", &limit).append_pair("orderBy", "-created");
                    format!("/ex/jira/{cloud}/rest/api/3/issue/{p}-{n}/comment")
                }
                (Linear, Section::Comments) => {
                    body = Some(json!({
                        "query": "query Conversation($filter: IssueFilter!, $count: Int!) {
                            issues(filter: $filter, first: 1) {
                                nodes { identifier comments(first: $count) { nodes { user { name } body createdAt } } }
                            }
                        }",
                        "variables":{"filter":{"team":{"key":{"eq":p}},"number":{"eq":n}},"count":LIMIT}
                    }));
                    "/graphql".into()
                }
                _ => return Err("invalid"),
            };
            url.set_path(&route);
        }
        Ok(Plan {
            section: self.section,
            provider,
            pulls: self.pulls,
            url,
            body,
            number: self.number,
            project: p.into(),
            page,
        })
    }
}
