//! r27-computer: the rules for one call, without the engine. Sam's MUST (2026-12-07): "Computer use access level should
//! match agent unless user/agent specifies otherwise". The level is the caller's own (its thread's or bot's), lowered
//! only by what she set for computer use (Settings, Tools; or the thread's or bot's menu). What each level means here
//! is the drawing's list: Plan never; Auto-edit asks each time (each turn, for each app); Auto asks once for each app
//! in a thread; Full access without asking. The never-apps are refused at every level, and a password field is never
//! typed into.

use lumen_proto::{Access, ComputerOverride, ComputerUse, NeverApp};

use crate::tools::{lower, rank};

/// What she allowed so far for this caller and app.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Granted {
    /// Allowed once, for this run (turn) of the thread.
    pub run: bool,
    /// Allowed for this thread.
    pub thread: bool,
    /// Allowed always for the app, on this computer.
    pub always: bool,
    /// Allowed beyond the caller's level, on its ask for more (this turn, or the thread, as she picked). Only this lets
    /// a call go on at Plan; what she allowed at a higher level does not, once she lowers it.
    pub more: bool,
}

impl Granted {
    pub fn any(self) -> bool {
        self.run || self.thread || self.always
    }
}

/// What the guard says of one call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Gate {
    /// Go ahead, at this level.
    Go(Access),
    /// Ask her first: the level it is asked under, whether the agent asks for more than it has, and whether she set
    /// "Always ask".
    Ask { level: Access, more: bool, always_ask: bool },
    /// Refused, with why.
    Off,
    Never(String),
    /// The level never uses the computer; `lowered` when that is what she set for computer use.
    Level { level: Access, lowered: bool },
}

/// The level computer use runs at for a caller: its own, lowered by hers.
pub fn level_for(own: Access, set: &ComputerUse, over: Option<&ComputerOverride>) -> Access {
    let mut l = if own == Access::Unknown { Access::Plan } else { own };
    if let Some(cap) = set.level.filter(|a| *a != Access::Unknown) {
        l = lower(l, cap);
    }
    if let Some(cap) = over.and_then(|o| o.level).filter(|a| *a != Access::Unknown) {
        l = lower(l, cap);
    }
    l
}

/// The guard for one call by a caller at `own` on `app` (its name and bundle id, as the computer gives them).
pub fn gate(
    own: Access,
    set: &ComputerUse,
    over: Option<&ComputerOverride>,
    app: &str,
    bundle: Option<&str>,
    granted: Granted,
    ask_more: bool,
) -> Gate {
    if !set.on {
        return Gate::Off;
    }
    if let Some(n) = never_app(&set.never, app, bundle) {
        return Gate::Never(n.name.clone());
    }
    let level = level_for(own, set, over);
    let always_ask = set.always_ask || over.is_some_and(|o| o.always_ask);
    let lowered = rank(level) < rank(if own == Access::Unknown { Access::Plan } else { own });
    match level {
        // She set Never herself (for the computer, the thread or the bot): never, and no card asks her again.
        Access::Plan if lowered => Gate::Level { level, lowered },
        // At its own Plan the agent may ask for more, on a card she allows or denies.
        Access::Plan if granted.more => Gate::Go(level),
        Access::Plan if ask_more => Gate::Ask { level, more: true, always_ask },
        Access::Plan => Gate::Level { level, lowered },
        // Asks each time: only what she allowed for this turn, or for the thread, or always.
        Access::AcceptEdits => if granted.any() { Gate::Go(level) } else { Gate::Ask { level, more: false, always_ask } },
        _ if always_ask => if granted.any() { Gate::Go(level) } else { Gate::Ask { level, more: false, always_ask } },
        Access::Auto => if granted.thread || granted.always || granted.run { Gate::Go(level) } else { Gate::Ask { level, more: false, always_ask } },
        _ => Gate::Go(level),
    }
}

/// An app on the never list, by bundle id or by name (any case, and "1Password 8" is 1Password).
pub fn never_app<'a>(never: &'a [NeverApp], app: &str, bundle: Option<&str>) -> Option<&'a NeverApp> {
    let fold = |s: &str| s.trim().to_lowercase();
    let a = fold(app);
    never.iter().find(|n| {
        let by_bundle = n.bundle_id.as_deref().zip(bundle).is_some_and(|(x, y)| fold(x) == fold(y));
        let name = fold(&n.name);
        let by_name = !name.is_empty() && (a == name || a.strip_prefix(&name).is_some_and(|r| r.starts_with(' ')));
        by_bundle || by_name
    })
}

/// Words that name a password field, in the languages the computer is most likely set to.
const PASSWORD_WORDS: &[&str] = &[
    "password", "passcode", "passwort", "mot de passe", "contraseña", "senha", "wachtwoord", "lösenord", "passord",
    "adgangskode", "salasana", "hasło", "heslo", "parola", "jelszó", "пароль", "密码", "密碼", "パスワード", "비밀번호",
];

/// A field never typed into: one the app marks as a password's, or one whose role or name says so.
pub fn is_password_field(is_password: Option<bool>, role: &str, label: &str) -> bool {
    if is_password == Some(true) {
        return true;
    }
    let r = role.to_lowercase();
    if r.contains("secure") || r.contains("password") {
        return true;
    }
    let l = label.to_lowercase();
    PASSWORD_WORDS.iter().any(|w| l.contains(w))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn on() -> ComputerUse {
        ComputerUse { on: true, ..Default::default() }
    }

    const NONE: Granted = Granted { run: false, thread: false, always: false, more: false };

    #[test]
    fn off_until_turned_on() {
        let set = ComputerUse::default();
        assert!(!set.on, "off on every computer until she turns it on there");
        assert_eq!(gate(Access::FullAccess, &set, None, "Safari", None, NONE, false), Gate::Off);
    }

    #[test]
    fn each_level_means_what_the_drawing_says() {
        let set = on();
        // Plan never (unless the agent asks for more and she allows it).
        assert_eq!(gate(Access::Plan, &set, None, "Safari", None, NONE, false), Gate::Level { level: Access::Plan, lowered: false });
        assert_eq!(
            gate(Access::Plan, &set, None, "Safari", None, NONE, true),
            Gate::Ask { level: Access::Plan, more: true, always_ask: false }
        );
        // Auto-edit asks each time: a grant for this turn goes on; none asks.
        assert!(matches!(gate(Access::AcceptEdits, &set, None, "Safari", None, NONE, false), Gate::Ask { more: false, .. }));
        let run = Granted { run: true, ..NONE };
        assert_eq!(gate(Access::AcceptEdits, &set, None, "Safari", None, run, false), Gate::Go(Access::AcceptEdits));
        // Auto asks once for each app in a thread.
        assert!(matches!(gate(Access::Auto, &set, None, "Safari", None, NONE, false), Gate::Ask { .. }));
        let thread = Granted { thread: true, ..NONE };
        assert_eq!(gate(Access::Auto, &set, None, "Safari", None, thread, false), Gate::Go(Access::Auto));
        // Full access without asking.
        assert_eq!(gate(Access::FullAccess, &set, None, "Safari", None, NONE, false), Gate::Go(Access::FullAccess));
        // An unknown level is Plan.
        assert!(matches!(gate(Access::Unknown, &set, None, "Safari", None, NONE, false), Gate::Level { .. }));
    }

    #[test]
    fn never_apps_at_every_level() {
        let set = on();
        for own in [Access::Plan, Access::AcceptEdits, Access::Auto, Access::FullAccess] {
            let all = Granted { run: true, thread: true, always: true, more: true };
            assert_eq!(gate(own, &set, None, "Passwords", None, all, true), Gate::Never("Passwords".into()));
            assert_eq!(gate(own, &set, None, "Keychain Access", None, all, false), Gate::Never("Keychain Access".into()));
            assert_eq!(gate(own, &set, None, "1Password 8", None, all, false), Gate::Never("1Password".into()));
            // By bundle id, whatever the name says.
            assert!(matches!(gate(own, &set, None, "Key", Some("com.apple.keychainaccess"), all, false), Gate::Never(_)));
        }
        // She took one out: it is an app like any other.
        let mut set = on();
        set.never.retain(|n| n.name != "1Password");
        assert_eq!(gate(Access::FullAccess, &set, None, "1Password", None, NONE, false), Gate::Go(Access::FullAccess));
        // And "1Passwords" is not 1Password.
        assert!(never_app(&ComputerUse::first_never(), "1Passwords", None).is_none());
    }

    #[test]
    fn it_differs_only_where_she_says() {
        // A lower level for computer use only, on the computer.
        let mut set = on();
        set.level = Some(Access::AcceptEdits);
        assert!(matches!(gate(Access::FullAccess, &set, None, "Safari", None, NONE, false), Gate::Ask { level: Access::AcceptEdits, .. }));
        // Never raises: a thread at Plan stays at Plan.
        assert!(matches!(gate(Access::Plan, &set, None, "Safari", None, NONE, false), Gate::Level { level: Access::Plan, lowered: false }));
        // Lowered to Plan for one thread: refused, and says she lowered it.
        let set = on();
        let over = ComputerOverride { thread_id: Some("t1".into()), bot_id: None, level: Some(Access::Plan), always_ask: false };
        assert_eq!(gate(Access::FullAccess, &set, Some(&over), "Safari", None, NONE, false), Gate::Level { level: Access::Plan, lowered: true });
        // What she allowed before she set it does not carry it on, and an agent's ask for more does not reach her.
        let before = Granted { run: true, thread: true, always: true, more: true };
        assert!(matches!(gate(Access::FullAccess, &set, Some(&over), "Safari", None, before, false), Gate::Level { .. }));
        assert!(matches!(gate(Access::FullAccess, &set, Some(&over), "Safari", None, NONE, true), Gate::Level { lowered: true, .. }));
        // At its own Plan, an ask for more she allowed lets it go on.
        let more = Granted { more: true, ..NONE };
        assert_eq!(gate(Access::Plan, &set, None, "Safari", None, more, false), Gate::Go(Access::Plan));
        // Always ask, at Full access: asks until she allows.
        let over = ComputerOverride { thread_id: None, bot_id: Some("b1".into()), level: None, always_ask: true };
        assert_eq!(
            gate(Access::FullAccess, &set, Some(&over), "Safari", None, NONE, false),
            Gate::Ask { level: Access::FullAccess, more: false, always_ask: true }
        );
        let run = Granted { run: true, ..NONE };
        assert_eq!(gate(Access::FullAccess, &set, Some(&over), "Safari", None, run, false), Gate::Go(Access::FullAccess));
        // She allowed it always for the app: every level from Auto-edit goes on.
        let always = Granted { always: true, ..NONE };
        assert_eq!(gate(Access::AcceptEdits, &set, None, "Safari", None, always, false), Gate::Go(Access::AcceptEdits));
    }

    #[test]
    fn password_fields_by_flag_role_or_name() {
        assert!(is_password_field(Some(true), "AXTextField", "Email"));
        assert!(is_password_field(None, "AXSecureTextField", ""));
        assert!(is_password_field(None, "password text", ""));
        assert!(is_password_field(None, "AXTextField", "Password"));
        assert!(is_password_field(None, "Edit", "Mot de passe"));
        assert!(!is_password_field(Some(false), "AXTextField", "Email"));
        assert!(!is_password_field(None, "AXButton", "Sign in"));
    }
}
