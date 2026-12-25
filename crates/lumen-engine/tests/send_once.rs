//! REMOTE.md "Once only" (round 9): a message, a queue change or an answer that carries a sendId is done once, however
//! often it arrives: twice in a row, at the same moment on two connections, after the engine restarted, and after a
//! connection cut at every byte of the request and of its reply. An Allow that waited on a phone (`seen`) is allowed
//! only while the request is still the one the phone showed. Against an engine with the fake agent.

mod common;

use std::{
    io,
    pin::Pin,
    sync::{Arc, Mutex},
    task::{Context, Poll},
    time::Duration,
};

use common::*;
use futures_util::{SinkExt, StreamExt};
use lumen_client::Client;
use lumen_proto::*;
use serde_json::{Value, json};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio_tungstenite::{WebSocketStream, client_async, tungstenite::Message};

async fn queue_texts(c: &Client, tid: &str) -> Vec<String> {
    let d = c.call::<ThreadOpen>(ThreadOpenParams { id: tid.into(), limit: None }).await.unwrap();
    d.queue.into_iter().map(|q| q.text).collect()
}

/// A thread whose agent is busy for 30 s, so every message sent to it waits in its queue.
async fn busy_thread(c: &Client, ev: &mut Events) -> Id {
    let tid = c.create_thread(create(None, Access::FullAccess, "slow")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    ev.until(|e| matches!(e, Event::Shell(s) if s.thread.id == tid && s.thread.run == RunState::Working)).await;
    tid
}

fn api(r: Result<Value, lumen_client::Error>) -> (ErrorCode, String) {
    match r {
        Err(lumen_client::Error::Api { code, message }) => (code, message),
        other => panic!("expected a refusal, got {other:?}"),
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_send_id_is_done_once_and_answered_as_the_first_time() {
    let h = Harness::new().await;
    let (c, snap, mut ev) = h.client().await;
    assert!(snap.engine.features.iter().any(|f| f == lumen_engine::once::FEATURE));
    let tid = busy_thread(&c, &mut ev).await;
    let send = json!({ "id": tid, "text": "once please", "sendId": "sid-once-000001" });
    let first = c.call_value("thread.send", send.clone()).await.unwrap();
    let again = c.call_value("thread.send", send.clone()).await.unwrap();
    assert_eq!(first, json!({ "queued": true }));
    assert_eq!(again, first, "the second gets the first's reply");
    assert_eq!(queue_texts(&c, &tid).await, ["once please"]);
    // Without a sendId it is as before: each send is a message.
    c.send(&tid, "twice").await.unwrap();
    c.send(&tid, "twice").await.unwrap();
    assert_eq!(queue_texts(&c, &tid).await, ["once please", "twice", "twice"]);

    // A queue change once: Remove twice, the second answered as the first, nothing else removed.
    let d = c.call::<ThreadOpen>(ThreadOpenParams { id: tid.clone(), limit: None }).await.unwrap();
    let qid = d.queue[1].id.clone();
    let un = json!({ "id": tid, "queuedId": qid, "sendId": "sid-unqueue-0001" });
    assert_eq!(c.call_value("thread.unqueue", un.clone()).await.unwrap(), json!({}));
    assert_eq!(c.call_value("thread.unqueue", un).await.unwrap(), json!({}));
    assert_eq!(queue_texts(&c, &tid).await, ["once please", "twice"]);
    // The same message's words changed once, and the change sent again does nothing more.
    let qid = d.queue[0].id.clone();
    let rq = json!({ "id": tid, "queuedId": qid, "text": "once, changed", "sendId": "sid-requeue-001" });
    c.call_value("thread.requeue", rq.clone()).await.unwrap();
    c.call_value("thread.requeue", rq).await.unwrap();
    assert_eq!(queue_texts(&c, &tid).await, ["once, changed", "twice"]);

    // The same sendId for another method or another thread is refused, and does nothing.
    let other =
        c.call_value("thread.unqueue", json!({ "id": tid, "queuedId": qid, "sendId": "sid-once-000001" })).await;
    assert_eq!(api(other).0, ErrorCode::BadRequest);
    let other = c.call_value("thread.send", json!({ "id": "t-other", "text": "x", "sendId": "sid-once-000001" })).await;
    assert_eq!(api(other).0, ErrorCode::BadRequest);
    // A sendId not of its form is refused.
    for bad in [json!("short"), json!("has a space in it"), json!(12345678), json!("x".repeat(65))] {
        let r = c.call_value("thread.send", json!({ "id": tid, "text": "x", "sendId": bad })).await;
        assert_eq!(api(r).0, ErrorCode::BadRequest, "{bad}");
    }
    assert_eq!(queue_texts(&c, &tid).await, ["once, changed", "twice"]);

    // A first that failed did nothing and is forgotten: the next with that sendId is done afresh.
    let empty = c.call_value("thread.send", json!({ "id": tid, "text": "  ", "sendId": "sid-afresh-0001" })).await;
    assert_eq!(api(empty).0, ErrorCode::BadRequest);
    let ok =
        c.call_value("thread.send", json!({ "id": tid, "text": "now with words", "sendId": "sid-afresh-0001" })).await;
    assert_eq!(ok.unwrap(), json!({ "queued": true }));
    assert_eq!(queue_texts(&c, &tid).await, ["once, changed", "twice", "now with words"]);
    c.stop(&tid).await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_same_send_on_two_connections_at_once_is_one_message() {
    let h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    let tid = busy_thread(&c, &mut ev).await;
    let (c2, _s2, _ev2) = h.client().await;
    for n in 0..20 {
        let p = json!({ "id": tid, "text": format!("together {n}"), "sendId": format!("sid-together-{n:04}") });
        let (a, b) = tokio::join!(c.call_value("thread.send", p.clone()), c2.call_value("thread.send", p));
        assert_eq!(a.unwrap(), b.unwrap());
    }
    let q = queue_texts(&c, &tid).await;
    assert_eq!(q.len(), 20, "{q:?}");
    for n in 0..20 {
        assert_eq!(q.iter().filter(|t| **t == format!("together {n}")).count(), 1);
    }
    c.stop(&tid).await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_send_id_is_kept_across_a_restart() {
    let mut h = Harness::new().await;
    let tid = {
        let (c, _snap, mut ev) = h.client().await;
        let tid = c.create_thread(create(None, Access::FullAccess, "hello")).await.unwrap();
        c.open_thread(&tid).await.unwrap();
        ev.until_run_ends(&tid).await;
        // Send Later, a day ahead: it waits in the queue across the restart.
        let at = lumen_engine::util::now_ms() + 24 * 3600 * 1000;
        let p = json!({ "id": tid, "text": "after the restart", "at": at, "sendId": "sid-restart-0001" });
        assert_eq!(c.call_value("thread.send", p).await.unwrap(), json!({ "queued": true }));
        c.close();
        tid
    };
    h.shutdown().await;
    h.running = Some(engine_at(&h.home()).await);
    let (c, _snap, _ev) = h.client().await;
    let at = lumen_engine::util::now_ms() + 24 * 3600 * 1000;
    let p = json!({ "id": tid, "text": "after the restart", "at": at, "sendId": "sid-restart-0001" });
    assert_eq!(c.call_value("thread.send", p).await.unwrap(), json!({ "queued": true }));
    assert_eq!(queue_texts(&c, &tid).await, ["after the restart"]);
    assert_eq!(h.engine().engine.once.len(), 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_allow_that_waited_is_allowed_only_while_the_request_is_the_one_shown() {
    let h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    // At Auto-edit the fake agent asks before its command.
    let tid = c.create_thread(create(None, Access::AcceptEdits, "request")).await.unwrap();
    c.open_thread(&tid).await.unwrap();
    let pending = ev.until_pending(&tid).await;
    let shown = serde_json::to_value(&pending).unwrap();
    let pid = pending.id().unwrap().to_string();
    assert_eq!(shown["type"], "request");

    // Another command than the one shown: refused as changed, and it still waits.
    let mut other = shown.clone();
    other["command"] = json!("rm -rf /");
    let r = c
        .call_value(
            "pending.answer",
            json!({ "id": pid, "decision": "allow", "seen": other, "sendId": "sid-allow-00001" }),
        )
        .await;
    let (code, msg) = api(r);
    assert_eq!(code, ErrorCode::Conflict);
    assert!(msg.starts_with(lumen_engine::once::CHANGED), "{msg}");
    let d = c.call::<ThreadOpen>(ThreadOpenParams { id: tid.clone(), limit: None }).await.unwrap();
    assert_eq!(d.pending.len(), 1, "nothing was allowed");
    // `seen` goes with an Allow only.
    let r = c.call_value("pending.answer", json!({ "id": pid, "decision": "deny", "seen": shown })).await;
    assert_eq!(api(r).0, ErrorCode::BadRequest);

    // The request as shown: allowed, and allowed once (the same sendId again is answered as the first).
    let allow = json!({ "id": pid, "decision": "allow", "scope": "once", "seen": shown, "sendId": "sid-allow-00002" });
    c.call_value("pending.answer", allow.clone()).await.unwrap();
    c.call_value("pending.answer", allow).await.unwrap();
    ev.until_run_ends(&tid).await;
    // Seen again after it was answered, with a new sendId: changed, nothing allowed.
    let r = c
        .call_value(
            "pending.answer",
            json!({ "id": pid, "decision": "allow", "seen": shown, "sendId": "sid-allow-00003" }),
        )
        .await;
    let (code, msg) = api(r);
    assert_eq!(code, ErrorCode::Conflict);
    assert!(msg.starts_with(lumen_engine::once::CHANGED), "{msg}");
}

// ------------------------------------------------------------------------------------------------------------------
// A connection cut at every byte

/// A TCP stream that stops after so many bytes each way: past its budget a write fails and a read ends, as a
/// connection that dropped there. It counts what went through.
struct Cut {
    tcp: tokio::net::TcpStream,
    write_left: usize,
    read_left: usize,
    counts: Arc<Mutex<(usize, usize)>>,
}

impl AsyncRead for Cut {
    fn poll_read(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<io::Result<()>> {
        if self.read_left == 0 {
            return Poll::Ready(Ok(()));
        }
        let n = self.read_left.min(buf.remaining());
        let mut small = ReadBuf::new(buf.initialize_unfilled_to(n));
        match Pin::new(&mut self.tcp).poll_read(cx, &mut small) {
            Poll::Ready(Ok(())) => {
                let got = small.filled().len();
                buf.advance(got);
                self.read_left -= got;
                self.counts.lock().unwrap().1 += got;
                Poll::Ready(Ok(()))
            }
            other => other,
        }
    }
}

impl AsyncWrite for Cut {
    fn poll_write(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &[u8]) -> Poll<io::Result<usize>> {
        if self.write_left == 0 {
            return Poll::Ready(Err(io::Error::new(io::ErrorKind::BrokenPipe, "cut")));
        }
        let n = self.write_left.min(buf.len());
        match Pin::new(&mut self.tcp).poll_write(cx, &buf[..n]) {
            Poll::Ready(Ok(w)) => {
                self.write_left -= w;
                self.counts.lock().unwrap().0 += w;
                Poll::Ready(Ok(w))
            }
            other => other,
        }
    }
    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.tcp).poll_flush(cx)
    }
    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.tcp).poll_shutdown(cx)
    }
}

/// A local connection through a [`Cut`], said hello on; what it counted by then.
async fn cut_connection(
    file: &EngineFile,
    write_left: usize,
    read_left: usize,
) -> Option<(WebSocketStream<Cut>, Arc<Mutex<(usize, usize)>>)> {
    let tcp = tokio::net::TcpStream::connect(("127.0.0.1", file.port)).await.unwrap();
    tcp.set_nodelay(true).unwrap();
    let counts = Arc::new(Mutex::new((0, 0)));
    let cut = Cut { tcp, write_left, read_left, counts: counts.clone() };
    let (mut ws, _) = client_async(format!("ws://127.0.0.1:{}/v1", file.port), cut).await.ok()?;
    let hello = json!({ "id": 1, "method": "hello", "params": { "token": file.token, "client": { "name": "cut", "version": "1" } } });
    ws.send(Message::Text(hello.to_string().into())).await.ok()?;
    loop {
        match tokio::time::timeout(Duration::from_secs(10), ws.next()).await.ok()?? {
            Ok(Message::Text(t)) if t.contains("\"id\":1") => break,
            Ok(_) => continue,
            Err(_) => return None,
        }
    }
    Some((ws, counts))
}

/// Sends one request on a cut connection and reads until its reply, the end or the cut; then lets the socket go.
async fn send_through_cut(file: &EngineFile, before: (usize, usize), write: usize, read: usize, frame: &str) {
    let Some((mut ws, _)) = cut_connection(file, before.0 + write, before.1 + read).await else {
        panic!("the hello must go through");
    };
    if ws.send(Message::Text(frame.to_string().into())).await.is_ok() {
        let _ = tokio::time::timeout(Duration::from_secs(2), async {
            while let Some(Ok(m)) = ws.next().await {
                if matches!(m, Message::Text(t) if t.contains("\"id\":2")) {
                    break;
                }
            }
        })
        .await;
    }
    drop(ws);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_send_cut_at_every_byte_and_sent_again_is_one_message() {
    let h = Harness::new().await;
    let (c, _snap, mut ev) = h.client().await;
    let file = lumen_client::engine_file(Some(&h.home())).unwrap();
    let tid = busy_thread(&c, &mut ev).await;
    let frame = |n: usize| {
        json!({ "id": 2, "method": "thread.send",
                "params": { "id": tid, "text": format!("cut {n:04}"), "sendId": format!("sid-cut-{n:06}") } })
        .to_string()
    };
    // What a whole exchange takes each way: the handshake and hello, then the request, then its reply.
    let (before, req_bytes, reply_bytes) = {
        let (mut ws, counts) = cut_connection(&file, usize::MAX, usize::MAX).await.unwrap();
        let before = *counts.lock().unwrap();
        ws.send(Message::Text(frame(9999).into())).await.unwrap();
        loop {
            if let Some(Ok(Message::Text(t))) = ws.next().await
                && t.contains("\"id\":2")
            {
                break;
            }
        }
        let after = *counts.lock().unwrap();
        (before, after.0 - before.0, after.1 - before.1)
    };
    assert!(req_bytes > 60 && reply_bytes > 10, "{req_bytes} {reply_bytes}");
    // Every cut: the request cut after k of its bytes (k = all of them: it arrived and its reply was never read),
    // then the reply cut after j of its bytes. Each is sent again whole, with its sendId, and checked: exactly one.
    let mut points: Vec<(usize, usize)> = (0..=req_bytes).map(|k| (k, 0)).collect();
    points.extend((1..reply_bytes).map(|j| (req_bytes, j)));
    let total = points.len();
    for (n, (w, r)) in points.into_iter().enumerate() {
        send_through_cut(&file, before, w, r, &frame(n)).await;
        let mine = format!("cut {n:04}");
        let there = queue_texts(&c, &tid).await.iter().filter(|t| **t == mine).count();
        if w < req_bytes {
            // A request cut short never arrived: the cut is real.
            assert_eq!(there, 0, "a request cut at {w} of {req_bytes} bytes was done");
        } else if r > 0 {
            // Part of its reply came back: it was done before the cut.
            assert_eq!(there, 1, "a reply cut at {r} bytes, and nothing there");
        }
        let again = c
            .call_value(
                "thread.send",
                json!({ "id": tid, "text": format!("cut {n:04}"), "sendId": format!("sid-cut-{n:06}") }),
            )
            .await
            .unwrap();
        assert_eq!(again, json!({ "queued": true }), "cut at {w}/{r}");
        let q = queue_texts(&c, &tid).await;
        assert_eq!(q.iter().filter(|t| **t == mine).count(), 1, "cut at {w} request bytes, {r} reply bytes: {q:?}");
        // Keep the queue under its cap: what was checked is taken out (with a sendId of its own, once).
        let d = c.call::<ThreadOpen>(ThreadOpenParams { id: tid.clone(), limit: None }).await.unwrap();
        for q in d.queue {
            c.call_value(
                "thread.unqueue",
                json!({ "id": tid, "queuedId": q.id, "sendId": format!("sid-un-{}", q.id) }),
            )
            .await
            .unwrap();
        }
    }
    eprintln!("{total} cuts: {req_bytes} request bytes, {reply_bytes} reply bytes");
    assert!(total > 70, "{total} cuts");
    // The one measured whole is in the ledger too: sent again, it is not a message.
    c.call_value("thread.send", json!({ "id": tid, "text": "cut 9999", "sendId": "sid-cut-009999" })).await.unwrap();
    assert!(queue_texts(&c, &tid).await.is_empty());
    c.stop(&tid).await.unwrap();
}
