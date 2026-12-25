//! ADDONS.md §7, lane gallery: the words of Lumen's `addon` tool, which lane core registers in `tools/mod.rs` and
//! judges. Core owns the tool; this file owns what it says. The catalogue's `tools!` macro takes its description as a
//! literal, so core either gives the `addon` entry [`ABOUT`] through a matcher that takes an expression, or registers
//! the tool beside the macro; [`props`] and [`REQUIRED`] are its arguments.
//!
//! The words lead with Sam's rule of 2026-12-02 (LANES.md r19, Amendment 1): every add-on screen follows the theme
//! that is on, so an agent is told first that plain HTML and `var(--…)` get that for free, and what is refused.

use serde_json::{Value, json};

/// The tool's description, as an agent reads it in the catalogue.
pub const ABOUT: &str = concat!(
    "Makes and changes Lumen add-ons, when the person asks for something Lumen doesn't do: a pane, a card drawn in a reply, ",
    "a slash command, a saved prompt, a badge on threads, a usage meter, something that runs when a turn finishes, tools ",
    "for every agent, a share target on the phone, or a look. Never edit Lumen's own files to add a feature an add-on can carry. ",
    "YOUR SCREENS GET LUMEN'S THEME FOR FREE: write plain HTML (h1, p, a, button, input, select, textarea, checkbox, table, ",
    "ul, code, pre, details, progress) and it already looks like Lumen in whatever theme is on, light, dark, Phosphor or ",
    "one she made, and changes with it live; a button is Lumen's key (class=\"secondary\" for the quiet one). For your own ",
    "CSS use only var(--…) tokens: colours var(--color-tx) text, var(--color-m1) and var(--color-m2) quieter text, ",
    "var(--color-g) ground, var(--color-s1) and var(--color-s2) raised grounds, var(--color-rule) lines, var(--color-acc) ",
    "and var(--color-acc-tx) the accent, var(--color-green), var(--color-red), var(--color-amber); fonts var(--font-sans), ",
    "var(--font-mono), var(--font-title); corners var(--radius); spacing calc(var(--spacing) * n). Icons: ",
    "<lumen-icon name=\"…\"></lumen-icon> or lumen.icon(name), with Lumen's icon names (check, x, plus, play, refresh-cw, ",
    "search, settings, inbox, bell, calendar-clock, circle-check, circle-x, loader-circle, list-checks, file-text, folder, ",
    "git-branch, terminal, globe…). A literal colour, a font-family that isn't var(--font-…), a radius not made from ",
    "var(--radius), !important on those, @import and @font-face are refused, each with the token to use. ",
    "Actions: list; read (id; \"guide\" answers the guide to writing a good add-on, with worked examples); check (manifest, ",
    "files: answers every problem at once, with its field, and saves nothing: call it before write or update); write ",
    "(manifest, files, threadId: puts an install card in the thread; nothing runs until the person allows it there); ",
    "update (id, manifest, files: a new version; one that asks for a new permission or part kind waits for her Allow, ",
    "the old version running meanwhile). ",
    "An add-on is addon.json plus the files its parts name (.html .js .css .png .svg .webp .woff2 .json .md; 5 MiB, 200 files). ",
    "addon.json: {format \"lumen-addon/1\", id (a-z 0-9 -, 2 to 40), name, version (semver), description, author (a name ",
    "the person gives; never an account or email), licence (SPDX), credits [{for: font|icons|picture|code, name, author, ",
    "licence, link}], icon (\"icon:<name>\" or an .svg file), logic (one .js file, optional), parts, permissions}. ",
    "Parts, each {kind, id, on: [\"computer\", \"phone\", \"fold\"] or [\"all\"]}: pane {title, entry (.html), icon, scope ",
    "thread|global}; card {entry, title, height ≤ 600}: drawn where a reply holds a ```addon:<add-on id>/<card id> block, ",
    "whose text the card gets as lumen.block.text, so tell the agent who writes replies to use it; command {name, ",
    "description, and template (text with {{args}} {{thread.title}} {{project.name}} {{date}}) or handler}; template ",
    "{title, text}; badge {handler: per thread {text ≤ 24, tone ok|warn|bad|info} or null, every ≥ 60 s}; usage {label, ",
    "handler: {used, limit, unit, resetsAt?}, every ≥ 300 s}; hook {when: turn.finished|turn.failed|request.waiting|",
    "question.waiting|thread.message|file.changed|log.line|schedule, match {project, agent, path, file, pattern, cron}, ",
    "handler}; tools {handler, agents \"all\" or ids, bots}: logic's tools() lists them, tool(name, args) runs one; ",
    "notify-action {title, when, handler}; share {title, prompt with {{shared}}, thread pick|new; phone and fold only}; ",
    "look {theme: a lumen-theme/1 file in the bundle whose id is the add-on's id or starts with it and a dash}. ",
    "Permissions (ask only for what the parts need; each is shown to her in words): threads \"read\" or \"write\" (write ",
    "posts as the add-on, never as her or an agent), net [hosts; https only], files [{project, path glob, mode read|write}], ",
    "commands true, notify true, secrets [NAMES she types on its page], events [what its hooks hear]. ",
    "Screens run in a sandboxed frame with no network and talk only through window.lumen: device, theme, part, block, ",
    "thread.current(), threads.list({limit}), thread.read(id), post(threadId, text), call(handler, args) (answers within ",
    "2 s: start long work and report back with say), fetch(url, init), storage.get/set, pane.open(partId), resize(height), ",
    "notify(title, body), icon(name), on(\"say\"|\"theme\"|\"thread\", fn). No timers when nothing changes: read again on ",
    "visibilitychange, on(\"thread\") or a Refresh key. ",
    "Logic runs only on the computer, in a sealed JavaScript sandbox (64 MiB, 2 s of CPU a call; no clock but lumen.now(), ",
    "no atob, no fetch of its own): top-level functions named by the parts' handler get (event, args) and may be async. ",
    "Host calls: lumen.threads.list(), lumen.thread.read(id), lumen.post(threadId, text), lumen.fetch(url, init) (only ",
    "granted hosts; a secret only as {{secret:NAME}} in a header or the body, filled in by Lumen; the answer is {status, headers, body, ",
    "base64}: body is the text when it reads as UTF-8, else base64 with base64: true), lumen.files.read/write/list, lumen.run(project, command) ({exitCode, output}; it asks the person each time with ",
    "the request card an agent's command uses, at every level but Plan, where nothing runs), lumen.notify(title, body, {threadId}), lumen.storage.get/set/",
    "delete/list, lumen.say(partId, data), lumen.log(text), lumen.now(). A hook's event: {when, threadId, projectId, ",
    "agentId, text, path, line, at}. ",
    "An add-on can never allow, deny or answer a request, change an access level, add an allow rule or skip a question. ",
    "One someone else shared shows its screens only until she grants more. Plan may list, read and check only."
);

/// The tool's arguments, as JSON Schema `properties`.
pub fn props() -> Value {
    json!({
        "action": {"type": "string", "enum": ["list", "read", "check", "write", "update"]},
        "id": {"type": "string", "description": "read and update: the add-on's id; read \"guide\": how to write a good add-on."},
        "manifest": {"type": "object", "description": "addon.json, as an object: {format: \"lumen-addon/1\", id, name, version, description, author, licence, credits, icon, logic, parts, permissions}."},
        "files": {"type": "object", "description": "Every file but addon.json: {\"<path>\": \"<its text>\"}; a picture or font as \"base64:<data>\"."},
        "threadId": {"type": "string", "description": "write: the thread the install card goes in (default: this thread)."}
    })
}

/// The arguments every call needs.
pub const REQUIRED: &[&str] = &["action"];

/// One line beside the visuals in what agents are told (as the theme tool's line is): where a new feature goes.
pub const AGENT_LINE: &str = "When the person asks for something Lumen doesn't do (a pane, a slash command, a check after each turn, a meter, a card in replies), make it an add-on with the addon tool and never by editing Lumen's own files; its screens get Lumen's theme for free, so write plain HTML and use var(--…) tokens.";

/// The guide (`docs/ADDONS-GUIDE.md`), answered by the tool's `read` with id "guide".
pub const GUIDE: &str = include_str!("../../../../docs/ADDONS-GUIDE.md");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_lead_with_the_theme_and_name_every_part_kind() {
        let at = ABOUT.find("YOUR SCREENS GET LUMEN'S THEME FOR FREE").expect("the theme rule is said");
        assert!(at < 500, "the theme rule comes first, before the actions");
        for kind in ["pane {", "card {", "command {", "template {", "badge {", "usage {", "hook {", "tools {", "notify-action {", "share {", "look {"] {
            assert!(ABOUT.contains(kind), "the words name the part kind {kind}");
        }
        for p in ["threads \"read\"", "net [", "files [", "commands true", "notify true", "secrets [", "events ["] {
            assert!(ABOUT.contains(p), "the words name the permission {p}");
        }
        assert!(ABOUT.contains("can never allow"), "safety line 4 is said");
        assert!(ABOUT.contains("{{secret:NAME}}"), "safety line 5 is said");
        assert!(ABOUT.contains("Never edit Lumen's own files"));
        assert!(ABOUT.chars().count() < 6000, "the description stays a description: {}", ABOUT.chars().count());
    }

    #[test]
    fn the_arguments_are_the_actions_of_section_7() {
        let p = props();
        let actions: Vec<&str> = p["action"]["enum"].as_array().unwrap().iter().map(|v| v.as_str().unwrap()).collect();
        assert_eq!(actions, ["list", "read", "check", "write", "update"]);
        assert_eq!(REQUIRED, ["action"]);
    }

    #[test]
    fn the_guide_is_carried() {
        assert!(GUIDE.starts_with("# Writing a good Lumen add-on"));
        assert!(GUIDE.contains("theme for free"));
    }
}
