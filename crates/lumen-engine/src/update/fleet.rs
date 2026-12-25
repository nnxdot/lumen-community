//! Owner-only machine snapshots and persistent, one-shot idle/maintenance jobs.
//! Discovery never publishes an offer to the shell, changes auto settings or invokes an installer.
use super::*;
use crate::setup::{health::write_atomic, updates::newer};
use chrono::Timelike;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{path::Path, sync::Mutex, time::Instant};

const FILE: &str = "maintenance.json";
#[derive(Clone, Serialize, Deserialize, Default, Debug)]
struct Queue {
    #[serde(default)]
    jobs: Vec<Job>,
    #[serde(default)]
    message: String,
}
#[derive(Clone, Serialize, Deserialize, Debug)]
struct Job {
    key: String,
    version: String,
    minute: Option<u32>,
}
impl Queue {
    // A claimed job is only an acknowledgement. Reconcile old maintenance.json
    // receipts against this process, never a staged download or remote offer.
    fn reconcile(&mut self, running: u64) {
        if self.message.strip_prefix("Requested lumen ")
            .and_then(|v| v.strip_prefix("Build ").unwrap_or(v).parse::<u64>().ok())
            .is_some_and(|v| v <= running)
        {
            self.message.clear();
        }
    }
}
impl Job {
    fn due(&self, now: u32) -> bool {
        self.minute.is_none_or(|n| (1440 + now - n) % 1440 < 30)
    }
}
pub(super) struct Fleet {
    queue: Mutex<Queue>,
    wake: Notify,
    sample: Mutex<Option<(Instant, sysinfo::System, Value)>>,
    check: tokio::sync::Mutex<()>,
}
impl Fleet {
    pub(super) fn load(home: &Path) -> Self {
        let mut queue: Queue =
            std::fs::read(home.join(FILE)).ok().and_then(|v| serde_json::from_slice(&v).ok()).unwrap_or_default();
        queue.reconcile(BUILD);
        Self {
            queue: Mutex::new(queue),
            wake: Notify::new(),
            sample: Mutex::default(),
            check: tokio::sync::Mutex::new(()),
        }
    }
    fn sample(&self, home: &Path) -> Value {
        let mut cached = self.sample.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((t, _, v)) = &*cached
            && t.elapsed() < Duration::from_secs(3)
        {
            return v.clone();
        }
        let mut system = cached.take().map(|(_, sys, _)| sys).unwrap_or_else(|| {
            let mut sys = sysinfo::System::new();
            sys.refresh_cpu_usage();
            std::thread::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL);
            sys
        });
        system.refresh_cpu_usage();
        system.refresh_memory();
        let disks = sysinfo::Disks::new_with_refreshed_list();
        let disk = disks
            .iter()
            .filter(|d| home.starts_with(d.mount_point()))
            .max_by_key(|d| d.mount_point().components().count());
        let gpu = (0..8).find_map(|i| {
            std::fs::read_to_string(format!("/sys/class/drm/card{i}/device/gpu_busy_percent"))
                .ok()?
                .trim()
                .parse::<u8>()
                .ok()
                .filter(|n| *n <= 100)
        });
        let v = json!({"cpu":system.global_cpu_usage().round() as u32,"total":system.total_memory(),"used":system.used_memory(),"free":disk.map(|d|d.available_space()),"disk":disk.map(|d|d.total_space()),"gpu":gpu});
        *cached = Some((Instant::now(), system, v.clone()));
        v
    }
}
impl Engine {
    fn queue(&self) -> Queue {
        self.updates.fleet.queue.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
    fn alter(&self, f: impl FnOnce(&mut Queue) -> ApiResult<()>) -> ApiResult<Queue> {
        let mut guard = self.updates.fleet.queue.lock().unwrap_or_else(|e| e.into_inner());
        let mut q = guard.clone();
        f(&mut q)?;
        write_atomic(&self.home.join(FILE), &serde_json::to_vec(&q).unwrap())
            .map_err(|_| ApiError::bad("Could not save maintenance queue"))?;
        *guard = q.clone();
        Ok(q)
    }
    pub(crate) fn fleet_pending(&self, key: &str) -> bool {
        self.queue().jobs.iter().any(|j| j.key == key)
    }
    // A queued app install was selected on the previous channel. Keep agent jobs intact.
    pub(super) fn cancel_channel_job(&self) -> ApiResult<()> {
        if self.fleet_pending("lumen") {
            self.alter(|q| {
                q.jobs.retain(|job| job.key != "lumen");
                q.message = "Lumen update canceled after changing release channels.".into();
                Ok(())
            })?;
        }
        Ok(())
    }
    async fn fleet_release(&self, installing: bool) -> Result<Option<(Release, bool)>, String> {
        if !self.updates.setup.set_up() {
            return Ok(None);
        }
        let m = self.update_list().await?;
        let mut i = self.updates.lock();
        let me = Me { build: BUILD, place: i.kept.place, first: i.kept.first };
        match choose(&m, &me, &i.kept.seen(), lumen_update::now_ms()) {
            Pick::Take { release, staged } if self.platform_has(release) => {
                if installing {
                    let mut seen = i.kept.seen();
                    seen.learn(&m);
                    i.kept.learn(seen);
                    self.updates.save(&i);
                }
                Ok(Some((release.clone(), staged)))
            }
            Pick::Stale => Err("Update list is stale".into()),
            Pick::Take { .. } => Err("No compatible download".into()),
            _ => Ok(None),
        }
    }
    pub(crate) async fn fleet_call(self: &Arc<Self>, method: &str, p: Value) -> ApiResult<Value> {
        if p["machineId"].as_str() != Some(&self.info.machine_id) {
            return Err(ApiError::bad("Machine changed. Refresh the list."));
        }
        if method == "machine.queue" {
            let key = p["key"].as_str().ok_or_else(|| ApiError::bad("Missing package"))?.to_string();
            let cancel = p["cancel"] == true;
            let minute = if p["minute"].is_null() {
                None
            } else {
                Some(
                    p["minute"]
                        .as_u64()
                        .filter(|n| *n < 1440)
                        .ok_or_else(|| ApiError::bad("Invalid maintenance time"))? as u32,
                )
            };
            let version = p["version"].as_str().unwrap_or("");
            if !cancel {
                let valid = if key == "lumen" {
                    self.updates.setup.set_up() && version.parse::<u64>().is_ok_and(|v| v > BUILD)
                } else {
                    self.lock().agents.iter().any(|a| {
                        a.id == key
                            && a.installed
                            && a.can_update
                            && !a.bot
                            && newer(version, a.version.as_deref().unwrap_or(""))
                    })
                };
                if !valid || version.len() > 64 {
                    return Err(ApiError::bad("Update unavailable"));
                }
            }
            let q = self.alter(|q| {
                q.jobs.retain(|j| j.key != key);
                if !cancel {
                    q.jobs.push(Job { key, version: version.to_owned(), minute })
                }
                q.message.clear();
                Ok(())
            })?;
            self.updates.fleet.wake.notify_one();
            return Ok(json!(q));
        }
        let start = Instant::now();
        let mut update = self.updates.state();
        let mut agents = self.lock().agents.clone();
        if p["check"] == true {
            let _guard = self.updates.fleet.check.try_lock().map_err(|_| ApiError::conflict("Already checking"))?;
            let (feed, latest) = tokio::join!(self.fleet_release(false), self.fetch_latest());
            update.offer = None;
            update.checked_at = Some(lumen_update::now_ms());
            update.error = None;
            match feed {
                Ok(Some((r, staged))) => {
                    update.offer = Some(UpdateOffer {
                        build: r.build,
                        version: r.version.clone(),
                        notes: r.notes.clone(),
                        size: self.updates.artifact_size(&r),
                        staged,
                    })
                }
                Err(e) => update.error = Some(e),
                _ => {}
            }
            for a in &mut agents {
                a.latest = latest.get(base_of(&a.id)).cloned();
            }
        }
        let agents:Vec<_>=agents.iter().filter(|a|a.installed||a.bot).map(|a|json!({"id":a.id,"name":a.name,"bot":a.bot,"version":a.version,"latest":a.latest,"way":a.update_way,"available":a.can_update && newer(a.latest.as_deref().unwrap_or(""),a.version.as_deref().unwrap_or(""))})).collect();
        let (failed, schedules) = {
            let st = self.lock();
            (
                st.threads.values().filter(|t| t.rec.shell.run == RunState::Failed).count(),
                st.schedules
                    .list
                    .iter()
                    .map(|k| json!({"name":k.schedule.name,"next":k.schedule.next_at}))
                    .collect::<Vec<_>>(),
            )
        };
        let installed = self.addons.infos();
        let addons: Vec<_> = installed
            .iter()
            .map(|a| {
                json!({"id":a.id,"name":a.name,"version":a.version,"available":null,"enabled":a.enabled,
                "held":a.held.as_ref().map(|h|json!({"version":h.version,"adds":h.adds}))})
            })
            .collect();
        let me = self.clone();
        let (sample, crashes) = tokio::task::spawn_blocking(move || {
            let resources = me.updates.fleet.sample(&me.home);
            let week = lumen_update::now_ms() - 7 * 86400000;
            (resources, crate::setup::crash::list(&me.home).iter().filter(|c| c.at > week).count())
        })
        .await
        .map_err(|_| ApiError::bad("Machine statistics unavailable"))?;
        Ok(
            json!({"metrics":sample,"update":update,"service":self.updates.setup.service,"agents":agents,"addons":addons,"schedules":schedules,"crashes":crashes,"failed":failed,"queue":self.queue(),"elapsed":start.elapsed().as_millis()}),
        )
    }
    fn quiet(&self) -> bool {
        let st = self.lock();
        st.schedules.ready
            && st.setup.working() == 0
            && !st
                .threads
                .values()
                .any(|t| t.run.is_some() || matches!(t.rec.shell.run, RunState::Waiting | RunState::Working))
    }
    fn claim(&self, j: &Job) -> ApiResult<()> {
        self.alter(|q| {
            let Some(k) = q.jobs.iter().position(|x| x.key == j.key && x.version == j.version && x.minute == j.minute)
            else {
                return Err(ApiError::conflict("Queue changed"));
            };
            q.jobs.remove(k);
            q.message = format!("Requested {} {}", j.key, j.version);
            Ok(())
        })?;
        Ok(())
    }
    async fn start_fleet_job(self: &Arc<Self>, j: &Job) -> ApiResult<()> {
        if j.key != "lumen" {
            let latest = self.fetch_latest().await;
            if !self.quiet() {
                return Ok(());
            }
            let valid = latest.get(base_of(&j.key)) == Some(&j.version)
                && self.lock().agents.iter().any(|a| {
                    a.id == j.key
                        && a.installed
                        && a.can_update
                        && newer(&j.version, a.version.as_deref().unwrap_or(""))
                });
            self.claim(j)?;
            if !valid {
                return Err(ApiError::conflict("Agent version changed. Check again."));
            }
            self.agent_job_start(AgentJobKind::Update, &j.key, None, true)?;
            return Ok(());
        }
        let Ok(_guard) = self.updates.busy.try_lock() else { return Ok(()) };
        let release = self.fleet_release(true).await.map_err(ApiError::bad)?;
        if !self.quiet() {
            return Ok(());
        }
        self.claim(j)?;
        let Some((r, staged)) = release.filter(|(r, _)| r.build.to_string() == j.version) else {
            return Err(ApiError::conflict("Build changed. Check again."));
        };
        let app = self.updates.setup.carrier == UpdateCarrier::App;
        {
            let mut i = self.updates.lock();
            if matches!(i.phase, UpdatePhase::Installing | UpdatePhase::Downloading) {
                return Err(ApiError::conflict("Already updating"));
            }
            i.chosen = Some((r.clone(), staged));
            i.error = None;
            if app {
                i.restart_asked = Some(lumen_update::now_ms());
                if i.phase == UpdatePhase::Failed {
                    i.phase = UpdatePhase::Idle
                }
            }
        }
        self.update_emit();
        if !app {
            self.update_engine(r).await
        }
        Ok(())
    }
    pub(crate) async fn fleet_timer(self: Arc<Self>) {
        while !self.closing.load(std::sync::atomic::Ordering::SeqCst) {
            let q = self.queue();
            if q.jobs.is_empty() {
                self.updates.fleet.wake.notified().await;
                continue;
            }
            let now = chrono::Local::now().num_seconds_from_midnight() / 60;
            if let Some(job) = q.jobs.iter().filter(|j| j.due(now)).min_by_key(|j| j.key == "lumen")
                && self.quiet()
                && let Err(e) = self.start_fleet_job(job).await
            {
                let _ = self.alter(|q| {
                    q.message = e.message;
                    Ok(())
                });
            }
            tokio::select! {_=tokio::time::sleep(Duration::from_secs(15))=>{},_=self.updates.fleet.wake.notified()=>{}}
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn receipts_follow_running_version() {
        for (msg, cleared) in [("Requested lumen 38", true), ("Requested lumen Build 38", true), ("Requested lumen 37", true),
            ("Requested lumen 39", false), ("Requested codex 38", false), ("Update failed", false)] {
            let mut queue = Queue { message: msg.into(), ..Default::default() };
            queue.reconcile(38);
            assert_eq!(queue.message.is_empty(), cleared);
        }
    }
    #[test]
    fn window_wraps_midnight() {
        let j = Job { key: "lumen".into(), version: "33".into(), minute: Some(1430) };
        assert!(j.due(0) && j.due(1430) && !j.due(20) && !j.due(1429));
    }
}
