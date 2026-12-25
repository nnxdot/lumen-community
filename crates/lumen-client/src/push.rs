//! A phone's side of push (`docs/PUSH.md`), kept here so it is tested on any computer: the key a device makes for
//! its token, opening what a push carries, and answering a request from its notice with the app closed.

use std::time::Duration;

use lumen_proto::*;
use lumen_relay_link::push as seal;

use crate::{Client, Error, Options, RemoteTarget, Target};

/// How long answering from a notice may take, from connecting to the engine's reply, before the notice says to open
/// Lumen instead. Under the ten seconds Android gives a notice's button before it counts the app as stuck.
pub const ANSWER_TIME: Duration = Duration::from_secs(8);
/// A push sent longer ago than this is not shown: the relay or the service held it, or someone replays it.
pub const STALE: i64 = 24 * 3600 * 1000;

/// A new key for a push token: 32 random bytes, base64url, as `push.register` takes it.
pub fn new_key() -> String {
    lumen_relay_link::wire::b64(&seal::new_key())
}

/// What a push says, opened with the device's key. `None` for anything this device cannot open or read, and for a
/// push sent more than a day before `now`.
pub fn open(key: &str, device_id: &str, sealed: &str, now: Time) -> Option<PushMessage> {
    let key = seal::read_key(key)?;
    let plain = seal::open(&key, device_id, sealed)?;
    let msg: PushMessage = serde_json::from_slice(&plain).ok()?;
    let sent = match &msg {
        PushMessage::Alert { sent, .. } | PushMessage::Gone { sent, .. } | PushMessage::Live { sent, .. } => *sent,
    };
    if now - sent > STALE {
        return None;
    }
    Some(msg)
}

/// Answers a request once, from its notice: connects to the paired computer as the app does (its addresses, then
/// its relay), sends `pending.answer` with scope once, and closes. An error when it cannot within `within`.
pub async fn answer_once(
    target: RemoteTarget,
    pending_id: &str,
    decision: Decision,
    within: Duration,
) -> Result<(), Error> {
    let opts = Options {
        client_name: "lumen-next-notice".into(),
        reconnect: false,
        target: Target::Remote(target),
        ..Options::default()
    };
    let work = async {
        let (client, _snap, _rx) = Client::connect(opts).await?;
        let r = client
            .answer(PendingAnswerParams {
                id: pending_id.to_string(),
                decision: Some(decision),
                scope: Some(Scope::Once),
                ..Default::default()
            })
            .await;
        client.close();
        r
    };
    tokio::time::timeout(within, work).await.map_err(|_| Error::Connection("no answer in time".into()))?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_push_opens_for_its_device_and_not_when_stale() {
        let key = new_key();
        let msg = PushMessage::Gone {
            alert_id: "al-1".into(),
            thread_id: "t-1".into(),
            machine_id: "m-1".into(),
            sent: 1_000,
        };
        let sealed = seal::seal(&seal::read_key(&key).unwrap(), "d-1", &serde_json::to_vec(&msg).unwrap()).unwrap();
        assert_eq!(open(&key, "d-1", &sealed, 2_000), Some(msg));
        assert_eq!(open(&key, "d-2", &sealed, 2_000), None);
        assert_eq!(open(&key, "d-1", &sealed, 1_000 + STALE + 1), None);
        assert_eq!(open(&new_key(), "d-1", &sealed, 2_000), None);
    }
}
