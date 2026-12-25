use crate::wire::code;

/// Why a relay connection could not be made or was ended by the relay.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The relay's address could not be read.
    BadAddress(String),
    /// The relay could not be reached: no answer, refused, TLS failed.
    Unreachable(String),
    /// Something answered that is not a relay, or a relay that refused the request outright (an HTTP status).
    NotARelay(String),
    /// The relay holds as many connections as it may (HTTP 503).
    RelayFull,
    /// No host with that id is connected to the relay (4404).
    HostNotThere,
    /// The host did not answer in time (4408).
    HostNoAnswer,
    /// Too many new connections a minute, for this host or from this address (4429).
    TooManyConnects,
    /// The host has as many streams open as it may (4430).
    TooManyStreams,
    /// The host has passed its bytes for the day (4431).
    DayLimit,
    /// The relay did not take the host's signature (4401).
    BadSignature,
    /// A newer control socket for the same host took this one's place (4409).
    Replaced,
    /// The relay is stopping (1001).
    RelayStopping,
    /// Any other close from the relay.
    Closed { code: u16, reason: String },
    /// The relay said something this library does not understand.
    Protocol(String),
    /// No answer within the time allowed.
    Timeout,
}

impl Error {
    /// The error for a close frame from the relay.
    pub fn from_close(code: u16, reason: &str) -> Error {
        match code {
            code::HOST_NOT_THERE => Error::HostNotThere,
            code::HOST_NO_ANSWER => Error::HostNoAnswer,
            code::TOO_MANY_CONNECTS => Error::TooManyConnects,
            code::TOO_MANY_STREAMS => Error::TooManyStreams,
            code::DAY_LIMIT => Error::DayLimit,
            code::BAD_SIGNATURE => Error::BadSignature,
            code::REPLACED => Error::Replaced,
            code::GOING_AWAY => Error::RelayStopping,
            _ => Error::Closed { code, reason: reason.to_string() },
        }
    }

    /// The close code behind this error, when the relay gave one.
    pub fn close_code(&self) -> Option<u16> {
        Some(match self {
            Error::HostNotThere => code::HOST_NOT_THERE,
            Error::HostNoAnswer => code::HOST_NO_ANSWER,
            Error::TooManyConnects => code::TOO_MANY_CONNECTS,
            Error::TooManyStreams => code::TOO_MANY_STREAMS,
            Error::DayLimit => code::DAY_LIMIT,
            Error::BadSignature => code::BAD_SIGNATURE,
            Error::Replaced => code::REPLACED,
            Error::RelayStopping => code::GOING_AWAY,
            Error::Closed { code, .. } => *code,
            _ => return None,
        })
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::BadAddress(s) => write!(f, "not a relay address: {s}"),
            Error::Unreachable(s) => write!(f, "could not reach the relay: {s}"),
            Error::NotARelay(s) => write!(f, "the relay refused: {s}"),
            Error::RelayFull => f.write_str("the relay is full"),
            Error::HostNotThere => f.write_str("the computer is not connected to the relay"),
            Error::HostNoAnswer => f.write_str("the computer did not answer through the relay"),
            Error::TooManyConnects => f.write_str("too many connections a minute through the relay"),
            Error::TooManyStreams => f.write_str("the computer has as many connections through the relay as it may"),
            Error::DayLimit => f.write_str("the computer has used its bytes through the relay for today"),
            Error::BadSignature => f.write_str("the relay did not accept this computer's key"),
            Error::Replaced => f.write_str("another connection with this computer's key took this one's place"),
            Error::RelayStopping => f.write_str("the relay is stopping"),
            Error::Closed { code, reason } => write!(f, "the relay closed the connection ({code}: {reason})"),
            Error::Protocol(s) => write!(f, "the relay said something unexpected: {s}"),
            Error::Timeout => f.write_str("the relay did not answer in time"),
        }
    }
}

impl std::error::Error for Error {}

impl From<Error> for std::io::Error {
    fn from(e: Error) -> Self {
        let kind = match e {
            Error::Timeout => std::io::ErrorKind::TimedOut,
            Error::Unreachable(_) => std::io::ErrorKind::ConnectionRefused,
            _ => std::io::ErrorKind::ConnectionAborted,
        };
        std::io::Error::new(kind, e)
    }
}
