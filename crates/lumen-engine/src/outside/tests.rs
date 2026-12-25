//! r29-spending (132): the readers on fixture histories written to a test folder (never the person's own), the
//! second look that reads only what is new, and the report that leaves Lumen's own sessions out.

use std::{
    collections::HashMap,
    io::Write,
    path::{Path, PathBuf},
};

use super::read::{self, Book, Carry, HOUR};
use super::*;

struct Tmp(PathBuf);

impl Tmp {
    fn new(tag: &str) -> Tmp {
        let p = std::env::temp_dir().join(format!("lumen-outside-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        Tmp(p)
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn write(p: &Path, lines: &[String]) {
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, lines.iter().map(|l| format!("{l}\n")).collect::<String>()).unwrap();
}

fn append(p: &Path, line: &str) {
    let mut f = std::fs::OpenOptions::new().append(true).open(p).unwrap();
    writeln!(f, "{line}").unwrap();
}

const T0: &str = "2026-12-01T10:00:00.000Z";
const T0_MS: Time = 1_796_119_200_000;

fn claude_msg(id: &str, req: &str, session: &str, model: &str, i: u64, o: u64, cr: u64, cw: u64, at: &str) -> String {
    serde_json::json!({
        "type": "assistant", "sessionId": session, "requestId": req, "timestamp": at, "uuid": format!("u-{id}-{req}"),
        "message": {"id": id, "role": "assistant", "model": model, "content": [{"type": "text", "text": "hi"}],
            "usage": {"input_tokens": i, "output_tokens": o, "cache_read_input_tokens": cr, "cache_creation_input_tokens": cw}}
    })
    .to_string()
}

fn places(home: &Path) -> Places {
    Places { home: home.to_path_buf(), xdg_data: None, pi_dir: None }
}

fn total(book: &Book, agent: &str) -> read::Sum {
    let mut s = read::Sum::default();
    for b in book.buckets().iter().filter(|b| b.agent == agent) {
        s.add(&b.sum);
    }
    s
}

#[test]
fn claude_code_counts_each_message_once_with_its_sub_agents() {
    let t = Tmp::new("claude");
    let dir = t.0.join(".claude/projects/-Users-you-work");
    let main = dir.join("s1.jsonl");
    write(
        &main,
        &[
            r#"{"type":"user","sessionId":"s1","message":{"role":"user","content":"hello"},"timestamp":"2026-12-01T09:59:00Z"}"#.into(),
            // One message, written as two lines (a text block and a tool call), each with the same usage.
            claude_msg("m1", "r1", "s1", "claude-sonnet-4-5-20250929", 10, 100, 1_000, 200, T0),
            claude_msg("m1", "r1", "s1", "claude-sonnet-4-5-20250929", 10, 100, 1_000, 200, T0),
            claude_msg("m2", "r2", "s1", "claude-unknown", 5, 50, 0, 0, T0),
            // Claude Code's own synthetic message: not the model's.
            claude_msg("m3", "r3", "s1", "<synthetic>", 0, 0, 0, 0, T0),
            // An older Claude Code wrote money.
            {
                let mut v: serde_json::Value = serde_json::from_str(&claude_msg("m4", "r4", "s1", "claude-sonnet-4", 1, 1, 0, 0, T0)).unwrap();
                v["costUSD"] = serde_json::json!(0.25);
                v.to_string()
            },
        ],
    );
    // A sub-agent's transcript under the session's folder, and a resumed session that copied m1.
    write(&dir.join("s1/subagents/agent-a1.jsonl"), &[claude_msg("m5", "r5", "s1", "claude-haiku-4-5", 100, 10, 0, 0, T0)]);
    write(&dir.join("s2.jsonl"), &[claude_msg("m1", "r1", "s2", "claude-sonnet-4-5-20250929", 10, 100, 1_000, 200, T0)]);

    let mut book = Book::default();
    let (changed, sources) = read::read_all(&mut book, &places(&t.0), &t.0.join("scratch"));
    assert!(changed);
    assert_eq!(sources, vec![OutsideSource { agent: "claude".into(), files: 3, money: true }]);
    let s = total(&book, "claude");
    assert_eq!(s.n, 4, "m1 once (two lines, and copied into s2), m2, m4, m5; the synthetic one not at all");
    assert_eq!((s.i, s.o, s.cr, s.cw), (10 + 5 + 1 + 100, 100 + 50 + 1 + 10, 1_000, 200));
    assert_eq!((s.priced, s.unpriced), (1, 3), "only m4 wrote its money");
    assert!((s.usd - 0.25).abs() < 1e-9);
    assert_eq!(s.worked, 0.0);
    let b = book.buckets();
    assert!(b.iter().all(|b| b.session == "s1" && b.hour == T0_MS), "the sub-agent's use is its session's: {b:?}");

    // A second look reads nothing again; a line added is read alone.
    let (changed, _) = read::read_all(&mut book, &places(&t.0), &t.0.join("scratch"));
    assert!(!changed);
    append(&main, &claude_msg("m6", "r6", "s1", "claude-sonnet-4-5", 1_000, 0, 0, 0, "2026-12-01T12:30:00Z"));
    let (changed, _) = read::read_all(&mut book, &places(&t.0), &t.0.join("scratch"));
    assert!(changed);
    assert_eq!(total(&book, "claude").n, 5);
    // A line still being written waits for its end.
    std::fs::OpenOptions::new().append(true).open(&main).unwrap().write_all(br#"{"type":"assistant","#).unwrap();
    let (changed, _) = read::read_all(&mut book, &places(&t.0), &t.0.join("scratch"));
    assert!(!changed);
    assert_eq!(total(&book, "claude").n, 5);
    // A file written again shorter is read again from its start, its messages counted afresh.
    write(&main, &[claude_msg("m1", "r1", "s1", "claude-sonnet-4-5-20250929", 10, 100, 1_000, 200, T0)]);
    read::read_all(&mut book, &places(&t.0), &t.0.join("scratch"));
    let s = total(&book, "claude");
    assert_eq!(s.n, 1 + 1, "m1 again (here or in s2, once) and the sub-agent's m5");
}

#[test]
fn codex_counts_what_the_session_count_grew_by() {
    let mut c = Carry { session: "from-name".into(), ..Default::default() };
    let tc = |at: &str, total: [u64; 3], last: [u64; 3]| {
        serde_json::json!({"timestamp": at, "type": "event_msg", "payload": {"type": "token_count", "info": {
            "total_token_usage": {"input_tokens": total[0], "cached_input_tokens": total[1], "output_tokens": total[2], "reasoning_output_tokens": 3, "total_tokens": 0},
            "last_token_usage": {"input_tokens": last[0], "cached_input_tokens": last[1], "output_tokens": last[2]},
            "model_context_window": 272000}}})
        .to_string()
    };
    assert!(read::codex_line(r#"{"timestamp":"x","type":"session_meta","payload":{"id":"sess-1","cwd":"/w"}}"#, &mut c).is_none());
    assert!(read::codex_line(r#"{"timestamp":"x","type":"turn_context","payload":{"model":"gpt-5-codex"}}"#, &mut c).is_none());
    assert!(read::codex_line(r#"{"timestamp":"x","type":"event_msg","payload":{"type":"token_count","info":null}}"#, &mut c).is_none());
    let u = read::codex_line(&tc(T0, [100, 60, 10], [100, 60, 10]), &mut c).unwrap();
    assert_eq!((u.session.as_str(), u.model.as_str(), u.i, u.cr, u.o, u.cw, u.at), ("sess-1", "gpt-5-codex", 40, 60, 10, 0, T0_MS));
    assert!(read::codex_line(&tc(T0, [100, 60, 10], [100, 60, 10]), &mut c).is_none(), "the same count again adds nothing");
    let u = read::codex_line(&tc(T0, [250, 100, 30], [150, 40, 20]), &mut c).unwrap();
    assert_eq!((u.i, u.cr, u.o), (110, 40, 20));
    // A count that fell (a new one) is read from the last call's own.
    let u = read::codex_line(&tc(T0, [5, 0, 1], [5, 0, 1]), &mut c).unwrap();
    assert_eq!((u.i, u.cr, u.o), (5, 0, 1));
    assert!(read::codex_line(r#"{"type":"response_item","payload":{"type":"message"}}"#, &mut c).is_none());
}

#[test]
fn codex_pi_and_opencode_histories_are_read_where_the_importers_look() {
    let t = Tmp::new("others");
    let id = "0199a3b2-1c2d-7e8f-9a0b-1c2d3e4f5a6b";
    write(
        &t.0.join(format!(".codex/sessions/2026/12/01/rollout-2026-12-01T10-00-00-{id}.jsonl")),
        &[
            r#"{"timestamp":"2026-12-01T10:00:00Z","type":"turn_context","payload":{"model":"gpt-5-codex"}}"#.into(),
            format!(
                r#"{{"timestamp":"{T0}","type":"event_msg","payload":{{"type":"token_count","info":{{"total_token_usage":{{"input_tokens":1000,"cached_input_tokens":400,"output_tokens":50}}}}}}}}"#
            ),
        ],
    );
    write(
        &t.0.join(".pi/agent/sessions/--Users-you-work--/2026-12-01T10-00-00_pi-sess.jsonl"),
        &[
            r#"{"type":"session","id":"pi-sess","timestamp":"2026-12-01T10:00:00Z","cwd":"/w"}"#.into(),
            r#"{"type":"message","id":"a","parentId":null,"timestamp":"2026-12-01T10:00:01Z","message":{"role":"user","content":"hi"}}"#.into(),
            format!(
                r#"{{"type":"message","id":"b","parentId":"a","timestamp":"{T0}","message":{{"role":"assistant","model":"claude-sonnet-4-5","provider":"anthropic","content":[],"usage":{{"input":20,"output":30,"cacheRead":400,"cacheWrite":0,"totalTokens":450,"cost":{{"input":0.0,"output":0.0,"cacheRead":0.0,"cacheWrite":0.0,"total":0.0123}}}},"timestamp":{T0_MS}}}}}"#
            ),
        ],
    );
    // OpenCode's database, in its older shape: a session and a sub-agent's under it.
    let db = t.0.join(".local/share/opencode/opencode.db");
    std::fs::create_dir_all(db.parent().unwrap()).unwrap();
    {
        let c = rusqlite::Connection::open(&db).unwrap();
        c.execute_batch(
            "CREATE TABLE session(id TEXT, parent_id TEXT, directory TEXT, title TEXT, time_created INTEGER, time_updated INTEGER);
             CREATE TABLE message(id TEXT, session_id TEXT, time_created INTEGER, data TEXT);
             INSERT INTO session VALUES('oc-1', NULL, '/w', 't', 0, 0), ('oc-2', 'oc-1', '/w', 'sub', 0, 0);",
        )
        .unwrap();
        let msg = |id: &str, s: &str, data: serde_json::Value| {
            c.execute("INSERT INTO message VALUES(?1, ?2, ?3, ?4)", rusqlite::params![id, s, T0_MS, data.to_string()]).unwrap();
        };
        msg("u1", "oc-1", serde_json::json!({"role": "user"}));
        msg("a1", "oc-1", serde_json::json!({"role": "assistant", "modelID": "claude-sonnet-4-5", "providerID": "anthropic", "cost": 0.5,
            "tokens": {"input": 10, "output": 20, "reasoning": 5, "cache": {"read": 100, "write": 7}}, "time": {"created": T0_MS}}));
        msg("a2", "oc-2", serde_json::json!({"role": "assistant", "modelID": "qwen3-coder", "cost": 0,
            "tokens": {"input": 1, "output": 1, "reasoning": 0, "cache": {"read": 0, "write": 0}}}));
    }

    let mut book = Book::default();
    let (changed, sources) = read::read_all(&mut book, &places(&t.0), &t.0.join("scratch"));
    assert!(changed);
    let names: Vec<_> = sources.iter().map(|s| (s.agent.as_str(), s.files, s.money)).collect();
    assert_eq!(names, [("codex", 1, false), ("pi", 1, true), ("opencode", 1, true)]);
    let b = book.buckets();
    let codex: Vec<_> = b.iter().filter(|b| b.agent == "codex").collect();
    assert_eq!(codex.len(), 1);
    assert_eq!((codex[0].session.as_str(), codex[0].model.as_str()), (id, "gpt-5-codex"), "the session from the rollout's name");
    assert_eq!((codex[0].sum.i, codex[0].sum.cr, codex[0].sum.o), (600, 400, 50));
    let pi = total(&book, "pi");
    assert_eq!((pi.n, pi.priced, pi.i, pi.o, pi.cr), (1, 1, 20, 30, 400));
    assert!((pi.usd - 0.0123).abs() < 1e-12 && pi.worked == 0.0, "Pi wrote its money: nothing worked out");
    let oc = total(&book, "opencode");
    assert_eq!((oc.n, oc.priced, oc.unpriced), (2, 1, 1));
    assert_eq!((oc.i, oc.o, oc.cr, oc.cw), (11, 26, 100, 7));
    assert!(b.iter().filter(|b| b.agent == "opencode").all(|b| b.session == "oc-1"), "the sub-agent's under its parent");
    // Nothing changed: nothing read again (the database not even copied).
    let (changed, _) = read::read_all(&mut book, &places(&t.0), &t.0.join("scratch"));
    assert!(!changed);
    assert!(!t.0.join("scratch").exists() || std::fs::read_dir(t.0.join("scratch")).unwrap().next().is_none(), "the copy is gone");
}

fn bucket(agent: &'static str, hour: Time, session: &str, model: &str, i: u64, usd: f64, worked: f64) -> Bucket {
    Bucket {
        agent,
        hour,
        model: model.into(),
        session: session.into(),
        sum: read::Sum { n: 1, i, usd, worked, priced: u32::from(usd > 0.0), ..Default::default() },
    }
}

#[test]
fn the_report_leaves_lumens_own_sessions_out_and_follows_the_ranges() {
    let day0 = 20_000i64; // a day number; days are 24 h from 0 here
    let cal_day = |t: Time| t.div_euclid(DAY);
    let cal_start = |d: i64| d * DAY;
    let now = day0 * DAY + 15 * HOUR + 30 * 60_000;
    let cal = Cal { month: ((day0 - 9) * DAY, (day0 + 21) * DAY), day: &cal_day, day_start: &cal_start };
    let h = |hours_back: i64| (now - hours_back * HOUR).div_euclid(HOUR) * HOUR;
    let snap = Snap {
        buckets: Arc::new(vec![
            bucket("claude", h(1), "mine", "claude-sonnet-4-5", 100, 0.0, 1.0),
            bucket("claude", h(2), "lumen", "claude-sonnet-4-5", 900, 0.0, 9.0),
            // An imported session: before its import its own, after it Lumen's.
            bucket("codex", h(40), "imported", "gpt-5-codex", 50, 0.0, 0.5),
            bucket("codex", h(3), "imported", "gpt-5-codex", 70, 0.0, 0.7),
            bucket("pi", (day0 - 20) * DAY, "old", "x", 7, 0.2, 0.0),
            bucket("opencode", now + HOUR, "later", "x", 1, 1.0, 0.0),
        ]),
        sources: vec![],
        read_at: Some(now - 5),
        revision: Some(now - 5),
    };
    let lumen = HashMap::from([("lumen".to_string(), Time::MIN), ("imported".to_string(), h(10))]);
    let r = report(&snap, false, &lumen, now, &cal);
    assert!(r.on && !r.reading && r.read_at == Some(now - 5));
    let keys = |v: &[OutsideRow]| v.iter().map(|x| x.key.clone()).collect::<Vec<_>>();
    assert_eq!(r.day.sum.sum.input, 100, "the last 24 hours: mine alone");
    assert_eq!(keys(&r.day.agents), ["claude"]);
    assert_eq!(r.days30.sum.sum.input, 100 + 50 + 7);
    assert_eq!(keys(&r.days30.agents), ["pi", "claude", "codex"], "reported costs first");
    assert_eq!(r.month.sum.sum.input, 100 + 50);
    assert!((r.days30.sum.worked - 0.0).abs() < 1e-9 && (r.days30.sum.sum.usd - 0.2).abs() < 1e-9);
    assert_eq!(keys(&r.days30.models), ["x", "claude-sonnet-4-5", "gpt-5-codex"]);
    // The days by agent: today's claude, two days back codex, twenty days back pi.
    assert_eq!(r.daily.days as usize, SPEND_DAILY_DAYS);
    let claude = r.daily.agents.iter().find(|s| s.key == "claude").unwrap();
    assert_eq!(claude.tokens[SPEND_DAILY_DAYS - 1], 100);
    assert!((claude.usd[SPEND_DAILY_DAYS - 1] - 0.0).abs() < 1e-9);
    assert_eq!(r.daily.replies.iter().sum::<u32>(), 3);
    // The hours: the claude hour only.
    assert_eq!(r.hourly.replies.iter().sum::<u32>(), 1);
    assert_eq!(r.hourly.totals.len(), 1);
    assert!((r.hourly.totals[0].sum.usd - 0.0).abs() < 1e-9, "reported costs only");
    // One model written two ways is one row.
    assert_eq!(model_key("claude-sonnet-4-5-20250929"), "claude-sonnet-4-5");
    assert_eq!(model_key("anthropic/claude-sonnet-4-5"), "claude-sonnet-4-5");
    assert_eq!(model_key("gpt-5-codex"), "gpt-5-codex");
    // Nothing read yet.
    let r = report(&Snap::default(), true, &HashMap::new(), now, &cal);
    assert!(r.reading && r.read_at.is_none() && r.month.agents.is_empty() && r.hourly.agents.is_empty());
}

#[test]
fn private_index_resumes_from_offsets_and_ignores_wrong_roots_or_corruption() {
    let tmp = Tmp::new("index");
    let at = places(&tmp.0);
    let file = at.home.join(".claude/projects/sample/chat.jsonl");
    let index = tmp.0.join("index.json");
    let make =
        |i: u32| claude_msg(&format!("m{i}"), "r", "session", "claude-sonnet-4-5", 10, 3, 0, 0, "2026-12-03T00:00:01Z");
    write(&file, &(0..10_000).map(make).collect::<Vec<_>>());
    let mut book = Book::default();
    let start = std::time::Instant::now();
    assert!(read::read_all(&mut book, &at, &tmp.0).0);
    let cold = start.elapsed();
    book.save(&index, &at);
    let json = std::fs::read_to_string(&index).unwrap();
    assert!(!json.contains("content") && !json.contains("requestId"));
    let start = std::time::Instant::now();
    let mut warm = Book::default();
    warm.restore(&index, &at);
    assert!(!read::read_all(&mut warm, &at, &tmp.0).0);
    eprintln!("10,000 usage messages: full {cold:?}, restored {:?}", start.elapsed());
    assert_eq!(total(&warm, "claude"), total(&book, "claude"));
    append(&file, &make(0));
    append(&file, &make(10000));
    assert!(read::read_all(&mut warm, &at, &tmp.0).0);
    assert_eq!(total(&warm, "claude").n, 10001);
    let mut empty = Book::default();
    empty.restore(&index, &places(&tmp.0.join("different")));
    assert!(empty.buckets().is_empty());
    std::fs::write(&index, b"broken").unwrap();
    empty.restore(&index, &at);
    assert!(empty.buckets().is_empty());
    assert!(read::read_all(&mut empty, &at, &tmp.0).0);
    assert_eq!(total(&warm, "claude"), total(&empty, "claude"));
    std::fs::write(&file, b"").unwrap();
    assert!(read::read_all(&mut warm, &at, &tmp.0).0);
    assert!(warm.buckets().is_empty());
}

// Hold the reader just after restoring its index. Views must already be able
// to use that snapshot even when there is a lot of new history to parse.
#[test]
fn cached_snapshot_is_visible_before_scanning_new_lines() {
    let tmp = Tmp::new("early");
    let at = places(&tmp.0);
    let file = at.home.join(".claude/projects/sample/chat.jsonl");
    let make = |id| claude_msg(id, "r", "one", "claude-sonnet-4-5", 10, 3, 0, 0, T0);
    write(&file, &[make("m1")]);
    let mut book = Book::default();
    assert!(read::read_all(&mut book, &at, &tmp.0).0);
    book.save(&tmp.0.join("outside-index-v1.json"), &at);
    append(&file, &make("m2"));
    let (tx, rx) = std::sync::mpsc::channel();
    let (go, wait) = std::sync::mpsc::channel();
    let rt = OutsideRt::default();
    let timeout = std::time::Duration::from_secs(5);
    assert!(rt.ask(T0_MS + HOUR, at, tmp.0.join("copies"), move |updated| {
        tx.send(updated).unwrap();
        if !updated {
            wait.recv_timeout(timeout).unwrap();
        }
    }));
    assert!(!rx.recv_timeout(timeout).unwrap());
    assert!(rt.reading());
    assert_eq!(rt.snap().buckets[0].sum.n, 1);
    go.send(()).unwrap();
    assert!(rx.recv_timeout(timeout).unwrap());
    assert_eq!(rt.snap().buckets[0].sum.n, 2);
    assert!(!rt.reading());
}

#[test]
fn older_buckets_drop_only_inferred_costs() {
    let mut sum = read::Sum { n: 10, worked: 6.1, i: 1_000_000, o: 100_000, cr: 500_000, ..Default::default() };
    sum.reported_only();
    sum.reported_only();
    assert_eq!(sum.worked, 0.0);
    assert_eq!(sum.unpriced, 10);
    let mut mixed = read::Sum { n: 2, priced: 1, unpriced: 1, usd: 1.5, i: 5000, ..Default::default() };
    mixed.reported_only();
    assert_eq!((mixed.usd, mixed.worked, mixed.unpriced), (1.5, 0.0, 1));
}
