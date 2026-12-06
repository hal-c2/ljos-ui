//! What `rtc` refuses, named as a browser names it: the DOMException a
//! promise of the same call would be rejected with (W3C webrtc §4.4.1).

use rtc::shared::error::Error;

/// A refusal: the DOMException's name and the message beside it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Refusal {
    pub name: &'static str,
    pub message: String,
}

impl Refusal {
    pub(crate) fn new(name: &'static str, message: impl Into<String>) -> Self {
        Refusal {
            name,
            message: message.into(),
        }
    }

    pub(crate) fn closed() -> Self {
        Refusal::new(INVALID_STATE, "the connection is closed")
    }

    pub(crate) fn not_open() -> Self {
        Refusal::new(INVALID_STATE, "the channel is not open")
    }

    /// What a script that calls a method that throws (`send`,
    /// `createDataChannel`) catches as `e.message`: the name first, as a
    /// browser's `String(e)` reads.
    pub(crate) fn thrown(&self) -> String {
        format!("{}: {}", self.name, self.message)
    }
}

pub(crate) const INVALID_STATE: &str = "InvalidStateError";
pub(crate) const OPERATION: &str = "OperationError";
pub(crate) const INVALID_ACCESS: &str = "InvalidAccessError";
const TYPE: &str = "TypeError";
const SYNTAX: &str = "SyntaxError";

impl From<Error> for Refusal {
    fn from(e: Error) -> Self {
        match e {
            Error::ErrConnectionClosed => Refusal::closed(),
            Error::ErrDataChannelNotOpen | Error::ErrDataChannelClosed => Refusal::not_open(),
            Error::ErrNoRemoteDescription => {
                Refusal::new(INVALID_STATE, "there is no remote description")
            }
            Error::ErrIncorrectSignalingState
            | Error::ErrPeerConnStateChangeInvalid
            | Error::ErrPeerConnStateChangeUnhandled => Refusal::new(INVALID_STATE, e.to_string()),
            Error::ErrSDPDoesNotMatchOffer | Error::ErrSDPDoesNotMatchAnswer => {
                Refusal::new(INVALID_MODIFICATION, e.to_string())
            }
            Error::ErrRetransmitsOrPacketLifeTime => Refusal::new(TYPE, e.to_string()),
            Error::ErrSessionDescriptionNoFingerprint
            | Error::ErrSessionDescriptionInvalidFingerprint
            | Error::ErrSessionDescriptionConflictingFingerprints => {
                Refusal::new(INVALID_ACCESS, e.to_string())
            }
            other => Refusal::new(OPERATION, other.to_string()),
        }
    }
}

const INVALID_MODIFICATION: &str = "InvalidModificationError";

/// A description or candidate a script passed that is not one.
pub(crate) fn syntax(message: impl Into<String>) -> Refusal {
    Refusal::new(SYNTAX, message)
}

/// An argument of the wrong kind.
pub(crate) fn type_error(message: impl Into<String>) -> Refusal {
    Refusal::new(TYPE, message)
}
