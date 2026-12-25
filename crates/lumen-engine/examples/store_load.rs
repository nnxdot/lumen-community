//! cargo run --profile fast-engine -p lumen-engine --example store_load
//! Use a fresh database and the same number of operations for every build.
use lumen_engine::store::Store;
use lumen_proto::{AgentEntry, Entry, UserEntry};
use std::time::{Duration, Instant};

fn report(label: &str, mut samples: Vec<Duration>) {
    samples.sort_unstable();
    let us = |p: usize| samples[(samples.len() * p).div_ceil(100) - 1].as_secs_f64() * 1e6;
    println!("{label}: n={} p50={:.1} p95={:.1} us", samples.len(), us(50), us(95));
}

#[cfg(unix)]
fn idle_rss() {
    std::thread::sleep(Duration::from_millis(250));
    let output =
        std::process::Command::new("ps").args(["-o", "rss=", "-p", &std::process::id().to_string()]).output().unwrap();
    assert!(output.status.success());
    println!("idle RSS: {} KiB", String::from_utf8_lossy(&output.stdout).trim());
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let dir = std::env::temp_dir().join(format!("lumen-store-load-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let (store, _) = Store::open(&dir.join("load.db")).unwrap();
    #[cfg(unix)]
    idle_rss();
    for t in 0..100 {
        let rows = (0..1000)
            .map(|i| {
                Entry::User(UserEntry::new(
                    i.to_string(),
                    i,
                    format!("broad match in conversation {t} message {i} about the render queue"),
                ))
            })
            .collect();
        store.put_fresh_entries(&t.to_string(), 0, rows);
        store.flush().await;
    }
    let mut agent: AgentEntry = serde_json::from_value(serde_json::json!({
        "id":"a", "at":1001, "agentId":"fake", "state":"working", "steps":[], "text":""
    }))
    .unwrap();
    let mut pages = vec![];
    let mut streams = vec![];
    let mut searches = vec![];
    let mut alone = vec![];
    for i in 0..120 {
        let start = Instant::now();
        let page = store.entries_before(&(i % 100).to_string(), "900", 64).await.unwrap().unwrap();
        assert_eq!(page.0.len(), 64);
        if i >= 20 {
            alone.push(start.elapsed());
        }
    }
    for round in 0..55 {
        let thread = round.to_string();
        let search = async {
            let start = Instant::now();
            assert_eq!(store.search("broad".into(), 40).await.unwrap().len(), 40);
            if round >= 5 {
                searches.push(start.elapsed());
            }
        };
        let page = async {
            for before in ["900", "836", "772", "708"] {
                let start = Instant::now();
                let (rows, more) = store.entries_before(&thread, before, 64).await.unwrap().unwrap();
                assert!(more && rows.len() == 64);
                if round >= 5 {
                    pages.push(start.elapsed());
                }
            }
        };
        let stream = async {
            for _ in 0..4 {
                agent.text.push_str("streaming reply ");
                let start = Instant::now();
                store.put_agent_entry("live", 0, &agent);
                store.flush().await;
                if round >= 5 {
                    streams.push(start.elapsed());
                }
            }
        };
        tokio::join!(biased; search, page, stream);
    }
    assert_eq!(store.entry("live", "a").await.unwrap(), Some(Entry::Agent(agent)));
    report("paging alone", alone);
    report("paging under load", pages);
    report("stream + flush", streams);
    report("search", searches);
    #[cfg(unix)]
    idle_rss();
    store.checkpoint().await;
    drop(store);
    std::fs::remove_dir_all(dir).unwrap();
}
