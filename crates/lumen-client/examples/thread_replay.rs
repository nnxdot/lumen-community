//! Replay UI requests, engine replies and events in delivery order, one JSON object per line.
//! No connection to a running engine or user data.
use lumen_client::{
    proto::{Event, ReplyFrame},
    threads::{Requests, Threads},
};
use serde_json::Value;
use std::io::{self, BufRead, Write};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut state = Threads::default();
    let tags = Requests::default();
    let mut out = io::stdout().lock();
    let measure = std::env::args().any(|s| s == "--measure");
    let history = std::env::args().any(|s| s == "--history");
    let mut elapsed = std::time::Duration::ZERO;
    for line in io::stdin().lock().lines() {
        let mut f: Value = serde_json::from_str(&line?)?;
        if let Some(method) = f["method"].as_str() {
            tags.track(f["id"].as_u64().unwrap(), method, &f["params"]);
        } else if let Some(name) = f["event"].as_str().map(str::to_owned) {
            let event = Event::from_parts(&name, f["data"].take())?;
            let start = std::time::Instant::now();
            let frame = state.event(f["seq"].as_u64().unwrap(), event);
            elapsed += start.elapsed();
            writeln!(out, "{frame}")?;
            continue;
        } else if f["status"] == "closed" {
            tags.clear();
            state.disconnected();
        } else if f.get("id").is_some() {
            let mut reply: ReplyFrame = serde_json::from_value(f)?;
            let start = std::time::Instant::now();
            state.reply(&tags, &mut reply);
            let frame = serde_json::to_string(&reply)?;
            if history {
                elapsed += start.elapsed();
            }
            writeln!(out, "{frame}")?;
            continue;
        }
        writeln!(out, "{f}")?;
    }
    if measure {
        eprintln!("{}", elapsed.as_secs_f64() * 1000.0);
    }
    Ok(())
}
