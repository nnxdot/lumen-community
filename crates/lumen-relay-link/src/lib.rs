//! What a Lumen Next engine uses to stay reachable through a relay, and what a device uses to reach it
//! (`docs/RELAY.md`).
//!
//! - A host: [`HostKey::load_or_make`], then [`Host::start`]; each device's stream comes out of [`Host::accept`].
//! - A device: [`dial`] with the relay and the host id from the pairing link.
//!
//! Both get a [`RelayStream`], an ordinary `AsyncRead + AsyncWrite` byte stream. This crate does no TLS to the
//! engine: the caller runs its own TLS over the stream, so the relay never sees what passes.

pub mod account;
mod conn;
mod device;
mod error;
mod host;
mod key;
/// Push (docs/PUSH.md): the push route's messages, and sealing a notice to a device's key.
pub mod push;
mod stream;
pub mod wire;

pub use conn::{CONNECT_TIME, Conn, FRAME_MAX, Relay};
pub use device::{JOIN_TIME, dial};
pub use error::Error;
pub use host::{Host, HostOptions, HostStatus};
pub use key::HostKey;
pub use stream::RelayStream;
