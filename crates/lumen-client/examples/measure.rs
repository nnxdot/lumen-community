//! Measures a running engine: `measure <home> <threads> <text>` starts that many threads with the
//! fake agent, opens them all, reads every event until each run ends, and prints counts. Used for
//! the engine report's numbers; resident memory and CPU are sampled from outside.

use std::{collections::HashSet, path::PathBuf, time::Instant};

use lumen_client::{Client, ClientEvent, Options};
use lumen_proto::*;

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let mut args = std::env::args().skip(1);
    let home = PathBuf::from(args.next().expect("home"));
    let n: usize = args.next().map(|s| s.parse().unwrap()).unwrap_or(1);
    let text = args.next().unwrap_or_else(|| "flood".into());
    let opts = Options { home: Some(home), client_name: "measure".into(), ..Options::default() };
    let (c, snap, mut rx) = Client::connect(opts).await.expect("connect");
    if !snap.agents.iter().any(|a| a.id == "fake" && a.installed) {
        while let Some(ev) = rx.recv().await {
            if let ClientEvent::Event { event: Event::Agents(a), .. } = ev
                && a.agents.iter().any(|a| a.id == "fake" && a.installed)
            {
                break;
            }
        }
    }
    // `later <seconds>`: one thread with a message scheduled an hour ahead, a saved prompt, then nothing (the one
    // Send Later timer must not wake meanwhile).
    if text == "later" {
        let id = c
            .create_thread(ThreadCreateParams {
                project_id: None,
                agent_id: "fake".into(),
                model: None,
                effort: None,
                access: Access::FullAccess,
                text: "hello".into(),
                worktree: None,
                base: None,
                attachments: None,
                mentions: None,
            })
            .await
            .unwrap();
        c.open_thread(&id).await.unwrap();
        let at =
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64 + 3_600_000;
        c.call::<ThreadSend>(ThreadSendParams {
            id: id.clone(),
            text: "later".into(),
            attachments: None,
            at: Some(at),
            mentions: None,
        })
        .await
        .unwrap();
        c.call::<PromptsPut>(PromptsPutParams { id: None, name: "p".into(), text: "t".into(), order: None, favorite: None })
            .await
            .unwrap();
        let _ = c.call::<SearchThreads>(SearchParams { query: "hello".into(), limit: 10 }).await.unwrap();
        tokio::time::sleep(std::time::Duration::from_secs(n as u64)).await;
        println!("held for {n} s with a message scheduled");
        return;
    }
    // `idle <seconds>`: stay connected with one thread open and do nothing.
    if text == "idle" {
        let id = c
            .create_thread(ThreadCreateParams {
                project_id: None,
                agent_id: "fake".into(),
                model: None,
                effort: None,
                access: Access::FullAccess,
                text: "hello".into(),
                worktree: None,
                base: None,
                attachments: None,
                mentions: None,
            })
            .await
            .unwrap();
        c.open_thread(&id).await.unwrap();
        tokio::time::sleep(std::time::Duration::from_secs(n as u64)).await;
        println!("held for {n} s");
        return;
    }
    let t0 = Instant::now();
    let mut ids = HashSet::new();
    for i in 0..n {
        let id = c
            .create_thread(ThreadCreateParams {
                project_id: None,
                agent_id: "fake".into(),
                model: None,
                effort: None,
                access: Access::FullAccess,
                text: format!("{text} {i}"),
                worktree: None,
                base: None,
                attachments: None,
                mentions: None,
            })
            .await
            .unwrap();
        c.open_thread(&id).await.unwrap();
        ids.insert(id);
    }
    let (mut events, mut texts, mut outputs, mut bytes) = (0usize, 0usize, 0usize, 0usize);
    let mut done = HashSet::new();
    while done.len() < n {
        let Some(ev) = rx.recv().await else { break };
        let ClientEvent::Event { event, .. } = ev else { continue };
        events += 1;
        match &event {
            Event::EntryText(t) => {
                texts += 1;
                bytes += t.append.len();
            }
            Event::StepOutput(_) => outputs += 1,
            Event::Shell(s) if ids.contains(&s.thread.id) && s.thread.run == RunState::Idle => {
                done.insert(s.thread.id.clone());
            }
            _ => {}
        }
    }
    let secs = t0.elapsed().as_secs_f64();
    println!(
        "threads {n} seconds {secs:.2} events {events} entry.text {texts} ({:.1}/s/thread) step.output {outputs} ({:.1}/s/thread) text bytes {bytes}",
        texts as f64 / secs / n as f64,
        outputs as f64 / secs / n as f64
    );
}
