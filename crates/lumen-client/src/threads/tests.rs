use super::*;

fn agent(i: usize) -> Value {
    json!({"type":"agent","id":i.to_string(),"agentId":"fake","at":1,"state":"working","text":"a😀","steps":[]})
}
fn detail(rows: Vec<Value>) -> Value {
    json!({"shell":{"id":"t"},"entries":rows,"pending":[],"queue":[],"more":true})
}
fn update(view: &mut View, name: &str, mut data: Value) -> Value {
    data["threadId"] = json!("t");
    view.update(&mut Event::from_parts(name, data).unwrap()).unwrap()
}
#[test]
fn pages_and_compaction() {
    let mut v = View::default();
    v.open(&detail((9984..10000).map(agent).collect())).unwrap();
    for i in (0..9984).step_by(64).rev() {
        let p = v.page(&(i + 64).to_string(), &detail((i..=i + 64).map(agent).collect())).unwrap();
        assert_eq!(p["take"].as_array().unwrap().len(), 64);
    }
    assert_eq!(v.ids.len(), 10000);
    assert_eq!(v.live.len(), LIVE_ROWS);
    assert_eq!(v.back("0"), Some(9999));
    assert!(v.page("4", &detail(vec![agent(2)])).is_none());
    v.compact();
    assert_eq!(v.ids.len(), 96);
    assert!(v.live.is_empty());
    let p = v.open(&detail(vec![agent(9998), agent(10000)])).unwrap();
    assert_eq!(p["reuse"], json!([1, null]));
    assert!(v.back("9999").is_none());
    assert_eq!(v.back("9998"), Some(1));
    assert_eq!(v.back("10000"), Some(0));
}
#[test]
fn utf16_text_stays_incremental() {
    let mut v = View::default();
    v.open(&detail(vec![agent(1)])).unwrap();
    for i in 0..100000 {
        let edit = update(&mut v, "entry.text", json!({"entryId":"1","append":"😀中"}));
        assert_eq!(edit["start"], 3 + i * 3);
        assert!(edit.to_string().len() < 100);
    }
    assert_eq!(v.live["1"].body["text"].as_str().unwrap().len(), 700005);
}
#[test]
fn parallel_steps_and_full_replacement() {
    let mut v = View::default();
    v.open(&detail(vec![agent(1)])).unwrap();
    for i in 0..42 {
        let step = json!({"id":i.to_string(),"kind":"run","state":"running","startedAt":1,"command":"check"});
        let edit = update(&mut v, "step", json!({"entryId":"1","step":step}));
        assert_eq!(edit[3], i);
    }
    for i in (0..42).rev() {
        for n in [1, 199, 1, 201, 10000, 0, 1] {
            let lines = (0..n).map(|n| n.to_string()).collect::<Vec<_>>();
            update(&mut v, "step.output", json!({"entryId":"1","stepId":i.to_string(),"lines":lines}));
        }
        let step = json!({"id":i.to_string(),"kind":"run","state":"ok","startedAt":1});
        let edit = update(&mut v, "step", json!({"entryId":"1","step":step}));
        assert_eq!(edit[4], json!(["state"]));
        let row = &v.live["1"].body["steps"][i];
        assert_eq!(row["command"], "check");
        assert_eq!(row["output"].as_array().unwrap().len(), 200);
        assert_eq!(row["output"][0], "9801");
        assert_eq!(row["output"][199], "0");
    }
    let e = update(&mut v, "entry", json!({"entry":agent(1)}));
    assert!(e["changed"]["steps"].is_null());
    assert!(v.live["1"].steps.is_empty());
}
#[test]
fn close_error_and_disconnect() {
    let tags = Requests::default();
    let mut threads = Threads { legacy: false, views: HashMap::new() };
    let mut reply = ReplyFrame { id: 1, ok: Some(detail(vec![agent(1)])), err: None };
    tags.track(1, "thread.open", &json!({"id":"t"}));
    tags.cancel(1);
    threads.reply(&tags, &mut reply);
    assert!(threads.views.is_empty());
    tags.track(1, "thread.open", &json!({"id":"t"}));
    threads.reply(&tags, &mut reply);
    let rev = reply.ok.unwrap()["_thread"]["rev"].clone();
    let ev = Event::from_parts("entry.text", json!({"threadId":"t","entryId":"1","append":"!"})).unwrap();
    let f: Value = serde_json::from_str(&threads.event(2, ev.clone())).unwrap();
    assert_eq!(f["_thread"]["from"], rev);
    assert_eq!(f["data"], ev.data());
    assert_eq!(f["seq"], 2);
    threads.disconnected();
    assert_eq!(threads.event(3, ev.clone()), ev.to_frame_json(3));
    assert!(threads.views["t"].live.is_empty());
}
#[test]
fn independent_threads_and_eviction() {
    let tags = Requests::default();
    let mut threads = Threads { legacy: false, views: HashMap::new() };
    for i in 0..80 {
        let k = i.to_string();
        tags.track(i, "thread.open", &json!({"id":k}));
        let mut d = detail(vec![agent(1)]);
        d["shell"]["id"] = json!(k);
        let mut reply = ReplyFrame { id: i, ok: Some(d), err: None };
        threads.reply(&tags, &mut reply);
    }
    assert_eq!(threads.views.len(), MAX_THREADS);
    for i in 0..80 {
        let e = Event::from_parts("entry.text", json!({"threadId":i.to_string(),"entryId":"1","append":i.to_string()}))
            .unwrap();
        let text = threads.event(i, e.clone());
        if i < 48 {
            assert_eq!(text, e.to_frame_json(i));
        } else {
            assert_eq!(threads.views[&i.to_string()].live["1"].body["text"], format!("a😀{i}"));
        }
    }
}

#[test]
fn whole_replies_then_partial_updates_keep_identity_and_order() {
    let mut v = View::default();
    v.open(&detail(vec![agent(1)])).unwrap();
    let step = |id: &str| json!({"id":id,"kind":"run","state":"running","startedAt":1,"output":["first"]});
    let reply = |steps: Vec<Value>| {
        let mut a = agent(1);
        a["steps"] = json!(steps);
        json!({"entry":a})
    };
    let send = |v: &mut View, steps| update(v, "entry", reply(steps))["changed"]["steps"].clone();
    assert_eq!(send(&mut v, vec![step("a")]), json!([0]));
    assert_eq!(send(&mut v, vec![step("a"), step("b")]), json!([1]));
    assert_eq!(send(&mut v, vec![step("a"), step("b")]), json!([]));
    assert_eq!(send(&mut v, vec![step("b"), step("a")]), Value::Null);
    let patch = update(&mut v, "step.output", json!({"entryId":"1","stepId":"a","lines":["second"]}));
    assert_eq!(patch["slot"], 1);
    assert_eq!(patch["start"], 1);
    assert_eq!(send(&mut v, vec![step("b"), step("a")]), json!([1]));
    let patch = update(&mut v, "step", json!({"entryId":"1","step":step("b")}));
    assert_eq!(patch[3], 0);
    assert_eq!(patch[4], json!([]));
}
