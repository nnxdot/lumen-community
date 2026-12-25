//! Return only fields rendered by Review. Drop URLs, account metadata, headers and raw error payloads.
use super::api::{LIMIT, Plan, Provider::*, Section};
use serde_json::{Value, json};

fn text<'a>(v: &'a Value, path: &str) -> &'a str {
    v.pointer(path).and_then(Value::as_str).unwrap_or_default()
}

// Atlassian Document Format. Keep text and block breaks, never links or media.
fn adf(v: &Value, out: &mut String) {
    match text(v, "/type") {
        "text" => out.push_str(text(v, "/text")),
        "hardBreak" => out.push('\n'),
        kind => {
            if let Some(children) = v["content"].as_array() {
                for child in children {
                    adf(child, out);
                }
            }
            if matches!(kind, "paragraph" | "heading" | "codeBlock") {
                out.push('\n');
            }
        }
    }
}

fn row(plan: &Plan, v: &Value) -> Result<Value, &'static str> {
    // Gitea's single issue endpoint can also resolve a PR number.
    if plan.provider == Gitea && !plan.pulls && v["pull_request"].is_object() {
        return Err("unavailable");
    }
    let (id, title, state, person, updated, description, source, target) = match plan.provider {
        Gitlab => (
            "iid",
            "/title",
            "/state",
            "/author/username",
            "/updated_at",
            "/description",
            "/source_branch",
            "/target_branch",
        ),
        Gitea => ("number", "/title", "/state", "/user/login", "/updated_at", "/body", "/head/ref", "/base/ref"),
        Bitbucket => (
            "id",
            "/title",
            "/state",
            "/author/display_name",
            "/updated_on",
            "/description",
            "/source/branch/name",
            "/destination/branch/name",
        ),
        Linear => ("number", "/title", "/state/name", "/assignee/name", "/updatedAt", "/description", "", ""),
        Jira => (
            "",
            "/fields/summary",
            "/fields/status/name",
            "/fields/assignee/displayName",
            "/fields/updated",
            "/fields/description",
            "",
            "",
        ),
    };
    let number = if plan.provider == Jira {
        text(v, "/key").rsplit_once('-').and_then(|(_, n)| n.parse::<u32>().ok())
    } else {
        v[id].as_u64().and_then(|n| u32::try_from(n).ok())
    }
    .filter(|n| *n > 0)
    .ok_or("response")?;
    if plan.number.is_some_and(|n| n != number) || text(v, title).is_empty() {
        return Err("response");
    }
    let key = match plan.provider {
        Linear => text(v, "/identifier").to_owned(),
        Jira => text(v, "/key").to_owned(),
        _ => format!("#{number}"),
    };
    if matches!(plan.provider, Linear | Jira) && !key.eq_ignore_ascii_case(&format!("{}-{number}", plan.project)) {
        return Err("response");
    }
    let mut body = String::new();
    if plan.number.is_some() {
        if plan.provider == Jira {
            adf(&v["fields"]["description"], &mut body);
        } else {
            body.push_str(text(v, description));
        }
    }
    let state = if plan.provider == Gitea && (v["merged"] == true || v["pull_request"]["merged"] == true) {
        "merged"
    } else {
        text(v, state)
    };
    Ok(json!({
        "key": key, "number": number, "title": text(v,title), "state": state, "person": text(v,person),
        "updated": text(v,updated), "description": body.trim(), "source": text(v,source), "target": text(v,target)
    }))
}

pub fn page(plan: &Plan, data: &Value, last: bool) -> Result<Value, &'static str> {
    if plan.provider == Linear && data["errors"].as_array().is_some_and(|v| !v.is_empty()) {
        return Err("graphql");
    }
    if let Some(section) = plan.section {
        return activity(plan, data, section);
    }
    let detail = plan.number.is_some();
    let values = match plan.provider {
        Jira => data["issues"].as_array(),
        Linear => data["data"]["issues"]["nodes"].as_array(),
        _ if detail => return Ok(json!({"rows":[row(plan,data)?],"next":null})),
        Bitbucket => data["values"].as_array(),
        _ => data.as_array(),
    }
    .ok_or("response")?;
    if detail && values.is_empty() {
        return Err("unavailable");
    }
    if values.len() > LIMIT || detail && values.len() != 1 {
        return Err("response");
    }
    let rows = values.iter().map(|v| row(plan, v)).collect::<Result<Vec<_>, _>>()?;
    let next = if detail || rows.is_empty() {
        None
    } else {
        let linear = &data["data"]["issues"]["pageInfo"];
        let cursor = match plan.provider {
            Jira => text(data, "/nextPageToken"),
            Linear if linear["hasNextPage"] == true => text(linear, "/endCursor"),
            Linear => "",
            Bitbucket if !data["next"].is_string() => "",
            Gitlab | Gitea if last || rows.len() < LIMIT => "",
            _ => return Ok(json!({"rows":rows,"next":(plan.page+1).to_string()})),
        };
        (!cursor.is_empty()).then_some(cursor)
    };
    Ok(json!({"rows":rows,"next":next}))
}

// Render plain text only. A result never supplies a URL or the next request.
fn activity(plan: &Plan, data: &Value, section: Section) -> Result<Value, &'static str> {
    let values = match plan.provider {
        Jira => &data["comments"],
        Bitbucket => &data["values"],
        Linear => {
            let issue = &data["data"]["issues"]["nodes"][0];
            let n = plan.number.ok_or("invalid")?;
            if !text(issue, "/identifier").eq_ignore_ascii_case(&format!("{}-{n}", plan.project)) {
                return Err("unavailable");
            }
            &issue["comments"]["nodes"]
        }
        Gitlab | Gitea => data,
    }
    .as_array()
    .ok_or("response")?;
    let mut rows = Vec::new();
    for entry in values.iter().take(LIMIT) {
        if section == Section::Files {
            let (name, patch) = match plan.provider {
                Gitlab => (text(entry, "/new_path"), text(entry, "/diff")),
                Gitea => (text(entry, "/filename"), text(entry, "/patch")),
                _ => return Err("invalid"),
            };
            if name.is_empty() {
                return Err("response");
            }
            rows.push(json!({"name":name,"body":patch,"date":""}));
            continue;
        }
        let (author, date, content) = match plan.provider {
            Gitlab => ("/author/username", "/created_at", "/body"),
            Gitea => ("/user/login", "/created_at", "/body"),
            Bitbucket => ("/user/display_name", "/created_on", "/content/raw"),
            Jira => ("/author/displayName", "/created", "/body"),
            Linear => ("/user/name", "/createdAt", "/body"),
        };
        let mut body = String::new();
        if plan.provider == Jira {
            adf(&entry["body"], &mut body)
        } else {
            body.push_str(text(entry, content))
        }
        if !body.trim().is_empty() {
            rows.push(json!({"name":text(entry,author),"date":text(entry,date),"body":body}));
        }
    }
    Ok(json!({"entries":rows,"capped":values.len()>=LIMIT}))
}
