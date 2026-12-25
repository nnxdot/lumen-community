//! r17-terms: no agent driver opens a CLI's sign-in or credential file. An agent's sign-in (its OAuth token, its
//! credential file) stays inside the agent's own program (Antigravity's terms, 6(a), and the same for every agent):
//! Lumen may look whether such a file is there, never what is in it. Read from the engine's own source: every function
//! that names one of these files, or a variable holding one, calls nothing that reads a file.

use std::path::Path;

/// The sign-in and credential files the agents keep (Claude Code's `.credentials.json`, Codex's and Pi's and Muse's
/// `auth.json`, Gemini's `oauth_creds.json`, and the like), and the names Lumen's code gives their paths.
const NAMES: &[&str] = &[
    ".credentials.json",
    "credentials.json",
    "auth.json",
    "oauth_creds.json",
    "google_accounts.json",
    "token.json",
    "auth_path",
];
/// What reads a file's contents.
const READS: &[&str] = &["read_to_string(", "fs::read(", "File::open(", "read_to_end(", "OpenOptions::new("];

fn sources(dir: &Path, out: &mut Vec<(String, String)>) {
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            sources(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            let text = std::fs::read_to_string(&p).unwrap();
            // Tests write such files on purpose (stand-ins); only the product's code counts.
            let text = text.split("#[cfg(test)]").next().unwrap_or("").to_string();
            out.push((p.display().to_string(), text));
        }
    }
}

/// Each function's text, by a plain cut at every `fn `.
fn functions(text: &str) -> Vec<&str> {
    let mut at: Vec<usize> = text.match_indices("\nfn ").map(|(i, _)| i).collect();
    at.extend(text.match_indices(" fn ").map(|(i, _)| i));
    at.sort();
    at.push(text.len());
    at.windows(2).map(|w| &text[w[0]..w[1]]).collect()
}

#[test]
fn no_driver_reads_an_agent_s_sign_in() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = vec![];
    sources(&src.join("agents"), &mut files);
    sources(&src.join("setup"), &mut files);
    for f in ["probe.rs", "usage.rs", "agent_env.rs", "spend.rs"] {
        let p = src.join(f);
        if p.is_file() {
            let text = std::fs::read_to_string(&p).unwrap();
            files.push((p.display().to_string(), text.split("#[cfg(test)]").next().unwrap_or("").to_string()));
        }
    }
    assert!(files.len() > 10, "the drivers were found");
    let mut bad = vec![];
    for (path, text) in &files {
        for f in functions(text) {
            let code: String = f.lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n");
            let names: Vec<&&str> = NAMES.iter().filter(|n| code.contains(**n)).collect();
            let reads: Vec<&&str> = READS.iter().filter(|r| code.contains(**r)).collect();
            if !names.is_empty() && !reads.is_empty() {
                let head = code.lines().next().unwrap_or("").trim().to_string();
                bad.push(format!("{path}: `{head}` names {names:?} and reads ({reads:?})"));
            }
        }
    }
    assert!(bad.is_empty(), "a driver reads an agent's sign-in:\n{}", bad.join("\n"));
}
