//! Alerts (`docs/NOTIFY.md`): the engine decides, once for every client, what is worth a notice, and sends it as one
//! small `alert` event. The person's choices (the kinds, the quiet hours, Pause) are kept here and applied before it
//! is sent. Desktop presence can defer a member phone alert until the person steps away.

use lumen_proto::*;

use crate::{
    engine::{ApiError, ApiResult, Engine, State},
    util::{cap_chars, new_id},
};

/// The key the settings are kept under in the store's `meta`.
const META_KEY: &str = "alerts";

impl Engine {
    /// Reads the person's choices from the store. Called once when the engine opens.
    pub(crate) async fn load_alerts(&self) {
        let found = self
            .store
            .read(|db| {
                use rusqlite::OptionalExtension;
                db.query_row("SELECT value FROM meta WHERE key=?1", [META_KEY], |r| r.get::<_, String>(0)).optional()
            })
            .await
            .ok()
            .flatten();
        if let Some(json) = found {
            match serde_json::from_str::<AlertSettings>(&json) {
                Ok(s) => *self.alerts.lock().unwrap_or_else(|p| p.into_inner()) = s,
                Err(e) => eprintln!("lumen-engine: the notification settings could not be read: {e}"),
            }
        }
    }

    pub(crate) fn alerts_get(&self, conn: u64) -> AlertsReply {
        let st = self.lock();
        let mut settings = self.alerts.lock().unwrap_or_else(|p| p.into_inner()).clone();
        if !st.conn_is_guest(conn) {
            st.desktop.fill(&mut settings);
            settings.desktop_active = Some(st.desktop.active());
            if st.conns.get(&conn).is_some_and(|c| c.device.is_some()) {
                settings.phone_muted = st.desktop.muted.iter().cloned().collect();
            }
        }
        AlertsReply { settings }
    }

    pub(crate) fn alerts_set(&self, p: AlertsSetParams) -> ApiResult<AlertsReply> {
        if let Some(Some(q)) = p.quiet {
            if q.from > 1439 || q.to > 1439 {
                return Err(ApiError::bad("quiet hours are minutes after midnight, 0 to 1439"));
            }
            if q.from == q.to {
                return Err(ApiError::bad("quiet hours must not start and end at the same minute"));
            }
        }
        // The state's lock first, then the settings', as everywhere: the event goes out in order.
        let mut st = self.lock();
        if p.phone_idle_minutes.is_some_and(|v| !matches!(v, 1 | 2 | 5 | 10)) {
            return Err(ApiError::bad("Choose an idle delay of 1, 2, 5 or 10 minutes."));
        }
        let mut settings = {
            let mut s = self.alerts.lock().unwrap_or_else(|p| p.into_inner());
            if let Some(k) = p.kinds {
                if let Some(v) = k.request {
                    s.kinds.request = v;
                }
                if let Some(v) = k.question {
                    s.kinds.question = v;
                }
                if let Some(v) = k.failure {
                    s.kinds.failure = v;
                }
                if let Some(v) = k.review {
                    s.kinds.review = v;
                }
            }
            if let Some(q) = p.quiet {
                s.quiet = q;
            }
            if let Some(v) = p.paused {
                s.paused = v;
            }
            s.clone()
        };
        self.store.put_meta(META_KEY, serde_json::to_string(&settings).expect("settings serialize"));
        self.phone_settings(&mut st, p.phone_idle_minutes, p.always_phone);
        st.desktop.fill(&mut settings);
        st.emit(Event::Alerts(AlertsEvent { settings: settings.clone() }));
        Ok(AlertsReply { settings })
    }

    /// Sends an alert for the thread's attention as it has just become, when it is worth one. `pending` is the
    /// request or question that has just been added, for a request's command, path or address. Under the state's
    /// lock, right after the thread's own `shell` event.
    pub(crate) fn raise_alert(&self, st: &mut State, tid: &str, pending: Option<&Pending>) {
        // CHANNELS.md: a request is sent to Telegram or Discord to be allowed there, where she turned that on.
        self.channels_request(st, tid, pending);
        // A side chat or second opinion shows beside its thread; it raises no notice of its own. r19-spawn: a helper's
        // request or question is its thread's: the notice names the thread that started it.
        let owner = match crate::side::side_of(st, tid) {
            Some(o) if o.kind == SideKind::Helper => o.thread_id.clone(),
            Some(_) => return,
            None => tid.to_string(),
        };
        let lifted = owner != tid;
        let tid = owner.as_str();
        // BOTS.md: a bot that watches the thread tells of it (one notice, in its name); a bot's own conversation none.
        let told = match self.bot_watch(st, tid) {
            crate::bots::Watched::Hidden => return,
            crate::bots::Watched::Nobody => None,
            crate::bots::Watched::Told { id, name } => Some((id, name)),
        };
        let Some(t) = st.threads.get(tid) else { return };
        let shell = &crate::spawn::lift(st, t.rec.shell.clone());
        if lifted && !matches!(shell.attention.kind, AttentionKind::Request | AttentionKind::Question) {
            return;
        }
        let kind = match shell.attention.kind {
            AttentionKind::Request => AlertKind::Request,
            AttentionKind::Question => AlertKind::Question,
            AttentionKind::Failure => AlertKind::Failure,
            AttentionKind::Review => AlertKind::Review,
            AttentionKind::Finished if told.is_some() => AlertKind::Finished,
            _ => return,
        };
        if shell.done || shell.snoozed_until.is_some() {
            return;
        }
        {
            let s = self.alerts.lock().unwrap_or_else(|p| p.into_inner());
            if s.paused || !s.kinds.on(kind) {
                return;
            }
            if let Some(q) = s.quiet
                && local_minute(self.clock.now()).is_some_and(|m| q.holds(m))
            {
                return;
            }
        }
        let a = &shell.attention;
        let mut alert = Alert {
            id: new_id("al"),
            thread_id: tid.to_string(),
            kind,
            at: a.at,
            title: shell.title.clone(),
            agent_id: shell.agent_id.clone(),
            project_id: shell.project_id.clone(),
            pending_id: a.pending_id.clone(),
            tool: a.tool,
            command: None,
            cwd: None,
            path: None,
            url: None,
            detail: None,
            exit_code: a.exit_code,
            files: None,
            bot_id: told.as_ref().map(|t| t.0.clone()),
            bot_name: told.map(|t| t.1),
            pct: None,
            addon: a.addon.clone(),
        };
        match (kind, pending) {
            (AlertKind::Request, Some(Pending::Request(r))) => {
                alert.command = r.command.clone();
                alert.cwd = r.cwd.clone();
                alert.path = r.path.clone();
                alert.url = r.url.clone();
                if alert.command.is_none() && alert.path.is_none() && alert.url.is_none() {
                    alert.detail = r.title.clone().or_else(|| a.detail.clone());
                }
            }
            (AlertKind::Review, _) => {
                alert.files = shell.change.as_ref().map(|c| c.files);
                alert.detail = a.detail.clone();
            }
            _ => alert.detail = a.detail.clone(),
        }
        alert.detail = alert.detail.map(|d| cap_chars(&d, 2_000));
        st.push_alert(&alert);
        st.emit(Event::Alert(AlertEvent { alert }));
    }
}

/// The minute of the day (0 to 1439) on this computer's clock at `t` (Unix milliseconds), in its own time zone.
/// `None` when the system cannot say.
pub fn local_minute(t: Time) -> Option<u32> {
    local_minute_imp(t)
}

#[cfg(unix)]
fn local_minute_imp(t: Time) -> Option<u32> {
    let secs: libc::time_t = (t.div_euclid(1000)) as libc::time_t;
    // SAFETY: localtime_r writes only into `tm`, which lives on this stack; both pointers are valid.
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    let r = unsafe { libc::localtime_r(&secs, &mut tm) };
    if r.is_null() {
        return None;
    }
    Some((tm.tm_hour as u32) * 60 + tm.tm_min as u32)
}

#[cfg(windows)]
fn local_minute_imp(t: Time) -> Option<u32> {
    use windows_sys::Win32::{
        Foundation::{FILETIME, SYSTEMTIME},
        System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime},
    };
    // FILETIME counts 100 ns from 1601-01-01; Unix time starts 11,644,473,600 s later.
    let ticks = (t.checked_add(11_644_473_600_000)?).checked_mul(10_000)?;
    let ticks = u64::try_from(ticks).ok()?;
    let ft = FILETIME { dwLowDateTime: ticks as u32, dwHighDateTime: (ticks >> 32) as u32 };
    let mut utc = SYSTEMTIME::default();
    let mut local = SYSTEMTIME::default();
    // SAFETY: each pointer is to a value on this stack of the type the call names; a null zone is the current one.
    unsafe {
        if FileTimeToSystemTime(&ft, &mut utc) == 0 {
            return None;
        }
        if SystemTimeToTzSpecificLocalTime(std::ptr::null(), &utc, &mut local) == 0 {
            return None;
        }
    }
    Some(local.wHour as u32 * 60 + local.wMinute as u32)
}

#[cfg(not(any(unix, windows)))]
fn local_minute_imp(_t: Time) -> Option<u32> {
    None
}
