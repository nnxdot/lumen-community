//! The Lumen Next relay (`docs/RELAY.md`): hosts prove a key and hold a control socket, devices dial a host id, and
//! each stream is joined and passed through untouched. It keeps nothing on disk and logs no content, keys or
//! tokens.

mod http;
mod limits;
mod relay;
pub mod settings;
mod tls;
pub use relay::{Server, Stats, StatsHandle, StatsNow};
pub use settings::Settings;
