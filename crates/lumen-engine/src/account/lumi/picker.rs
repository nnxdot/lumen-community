// Discord sees display labels and array offsets only. The destination, account,
// snapshot and one-time nonce never come from a component's submitted values.
use super::*;

// Never copy signed attachment links into the journal or a follow-up DM.
fn private_answer(text: &str) -> String {
    static ATTACHMENT: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"(?i)https?://(?:cdn\.discordapp\.com|media\.discordapp\.net)/attachments/[^\s<>]+").unwrap()
    });
    let clean = ATTACHMENT.replace_all(text.trim(), "[Discord attachment]");
    crate::util::cap_chars(&clean, 1350)
}

#[test]
fn hides_signed_urls_in_thread_replies() {
    assert_eq!(
        private_answer("See https://cdn.discordapp.com/attachments/1/2/report.png?hm=private for details."),
        "See [Discord attachment] for details."
    );
}

#[derive(Default)]
pub(super) struct Picker {
    threads: Vec<(Id, String, Access)>,
    projects: Vec<(Id, String)>,
    agents: Vec<(Id, String)>,
    cap: Option<Access>,
}

impl Picker {
    pub(super) fn make(engine: &Engine, bot: &str, request: &str, suggested: Option<&String>) -> Self {
        let st = engine.lock();
        let Some(rec) = st.bots.rec(bot) else { return Self::default() };
        let query = request.to_lowercase();
        let mut threads: Vec<_> = st
            .threads
            .values()
            .map(|t| &t.rec.shell)
            .filter(|s| !s.done && !s.archived && s.side_of.is_none() && !st.bots.is_bot_thread(&s.id))
            .collect();
        threads.sort_by_key(|s| {
            std::cmp::Reverse((
                suggested == Some(&s.id),
                !s.title.is_empty() && query.contains(&s.title.to_lowercase()),
                s.updated_at,
            ))
        });
        let mut projects: Vec<_> = st.projects.values().collect();
        projects.sort_by_key(|p| (!query.contains(&p.name.to_lowercase()), p.order));
        let mut agents: Vec<_> = st.agents.iter().filter(|a| a.installed && !a.bot).collect();
        agents.sort_by_key(|a| (!query.contains(&a.name.to_lowercase()), a.id != rec.bot.agent_id));
        Self {
            cap: Some(rec.bot.access),
            threads: threads.into_iter().take(25).map(|s| (s.id.clone(), s.title.clone(), s.access)).collect(),
            projects: projects.into_iter().take(25).map(|p| (p.id.clone(), p.name.clone())).collect(),
            agents: agents.into_iter().take(25).map(|a| (a.id.clone(), a.name.clone())).collect(),
        }
    }

    pub(super) fn labels(&self, level: Access) -> Value {
        let short = |s: &str| crate::util::cap_chars(s, 56);
        json!({
            "cap":lower(self.cap.unwrap_or(Access::Plan),level),
            "threads":self.threads.iter().map(|(_,name,access)|json!([short(name),access])).collect::<Vec<_>>(),
            "projects":self.projects.iter().map(|(_,name)|short(name)).collect::<Vec<_>>(),
            "agents":self.agents.iter().map(|(_,name)|short(name)).collect::<Vec<_>>()
        })
    }

    fn resolve(&self, engine: &Engine, link: &Link, bot: &str, pick: &Value) -> Option<Destination> {
        let st = engine.lock();
        let cap = lower(link.bots.iter().find(|(id, _)| id == bot)?.1, st.bots.rec(bot)?.bot.access);
        let index = |k: &str| usize::try_from(pick[k].as_u64()?).ok();
        let mut d = Destination {
            machine_id: engine.info.machine_id.clone(),
            thread_id: None,
            project_id: None,
            agent_id: None,
            title: None,
            access: Access::Plan,
        };
        if let Some(i) = index("thread") {
            let (id, title, access) = self.threads.get(i)?;
            let s = &st.threads.get(id)?.rec.shell;
            if &s.title != title || s.done || s.access != *access || *access != lower(cap, *access) {
                return None;
            }
            d.access = *access;
            d.thread_id = Some(id.clone());
        } else {
            let (id, name) = self.projects.get(index("project")?)?;
            if &st.projects.get(id)?.name != name {
                return None;
            }
            let (agent, _) = self.agents.get(index("agent")?)?;
            engine.check_agent(&st, agent).ok()?;
            d.project_id = Some(id.clone());
            d.agent_id = Some(agent.clone());
            d.title = Some(
                pick["title"]
                    .as_str()
                    .filter(|s| !s.trim().is_empty() && s.chars().count() <= 80 && !s.chars().any(char::is_control))?
                    .into(),
            );
        }
        Some(d)
    }
}

impl Engine {
    pub(super) async fn discord_pick(self: &Arc<Self>, k: &Kept, svc: &Service, link: &Link, job: &Job) {
        let pick = job.pick.as_ref().unwrap_or(&Value::Null);
        let review = {
            let rt = self.account_rt();
            rt.reports
                .iter()
                .find(|r| r.key == job.key && r.current(k))
                .map(|r| (r.nonce.clone(), r.bot.clone(), r.picker.clone(), expired_file(&r.report)))
        };
        let Some((nonce, bot, picker, expired)) = review else { return };
        let decline = pick["decline"] == true;
        let destination = picker.resolve(self, link, &bot, pick);
        if !decline && (destination.is_none() || expired) {
            let _ = discord_result(
                svc,
                &k.session,
                json!({"op":"review","id":link.id,"key":job.key,"bot":bot,"blocked":true}),
            )
            .await;
            return;
        }
        let q = Change {
            op: if decline { "decline" } else { "discordDeliver" }.into(),
            bot_id: bot,
            nonce: Some(nonce),
            destination,
            thread_id: None,
            access: None,
            auto_reports: None,
            style: None,
            id: None,
        };
        let _ = self.decide_report(k, svc, q, None).await;
    }

    pub(super) fn watch_report(
        self: &Arc<Self>,
        k: &Kept,
        key: String,
        tid: String,
        bot: String,
        mut ticket: oneshot::Receiver<Id>,
    ) {
        let Some(link) = &k.lumi else { return };
        let link = link.clone();
        let uid = link.id.clone();
        let session = k.session.clone();
        let weak = Arc::downgrade(self);
        tokio::spawn(async move {
            let mut waiting = false;
            let mut entry = None;
            for _ in 0..1800 {
                tokio::time::sleep(Duration::from_secs(4)).await;
                let Some(engine) = weak.upgrade() else { return };
                let Some(cur) =
                    engine.account_rt().kept.clone().filter(|c| c.session == session && c.lumi.as_ref() == Some(&link))
                else {
                    return;
                };
                if entry.is_none() {
                    match ticket.try_recv() {
                        Ok(id) => entry = Some(id),
                        Err(oneshot::error::TryRecvError::Empty) => continue,
                        Err(_) => return,
                    }
                }
                let eid = entry.as_deref().unwrap();
                let ready = {
                    let st = engine.lock();
                    if st.bots.paused || !st.bots.rec(&bot).is_some_and(|b| b.bot.on) {
                        return;
                    }
                    let Some(t) = st.threads.get(&tid) else { return };
                    if t.rec.active_entry.as_deref() == Some(eid) {
                        if waiting || t.rec.shell.run != RunState::Waiting {
                            continue;
                        }
                        false
                    } else {
                        true
                    }
                };
                let mut reply = String::new();
                let phase = if ready {
                    let Ok(Some(Entry::Agent(a))) = engine.store.entry(&tid, eid).await else { return };
                    match a.state {
                        AgentEntryState::Done => {
                            reply = private_answer(&a.text);
                            "idle"
                        }
                        AgentEntryState::Stopped => "stopped",
                        AgentEntryState::Failed => "failed",
                        _ => continue,
                    }
                } else {
                    "waiting"
                };
                if !engine
                    .account_rt()
                    .kept
                    .as_ref()
                    .is_some_and(|c| c.session == session && c.lumi.as_ref() == Some(&link))
                {
                    return;
                }
                if !reply.is_empty() {
                    engine.report_line(&bot, eid, Some((&reply, Some(tid.clone()))));
                }
                let Ok(svc) = service(&cur, &engine) else { return };
                if discord_result(
                    &svc,
                    &session,
                    json!({"op":"task_state","key":key,"id":uid,"phase":phase,"bot":bot,"text":reply}),
                )
                .await
                .is_err()
                {
                    return;
                }
                if ready {
                    return;
                }
                waiting = true;
            }
        });
    }
}
