//! What a worker tells its owner.

use std::time::Duration;

use crate::WorkerValue;

/// Which worker a [`Delivery`] is from: its owner, and which of the owner's
/// workers. An owner that changes its script starts a new worker under a
/// new generation; what the old one still answers says so, and the owner
/// decides whether it still wants it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct WorkerId {
    pub owner: u64,
    pub generation: u32,
}

/// What went wrong in a worker that is more than an exception: the worker's
/// fault, not the application's. An exception a script throws is a
/// [`Delivery::Warning`], as Qt logs it, and the worker answers on.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum WorkerFault {
    /// The script ran out of heap. The worker collects and answers the next
    /// message.
    #[error("{label}: out of memory")]
    OutOfMemory { label: String },
    /// The script ran past the worker's time limit
    /// ([`crate::WorkerLimits::deadline`]) and was interrupted. The worker
    /// answers the next message.
    #[error("{label}: interrupted after {after:?}")]
    Interrupted { label: String, after: Duration },
    /// The worker's thread panicked. The worker has ended: what is sent to
    /// it after is refused ([`crate::Refused::Stopped`]).
    #[error("{label}: panic: {message}")]
    Panic { label: String, message: String },
}

impl WorkerFault {
    /// The fault's kind as faults are named everywhere else
    /// (`JsOutOfMemory`, `JsInterrupted`, `Panic`), for an ErrorBoundary's
    /// `fault.kind`.
    pub fn kind(&self) -> &'static str {
        match self {
            Self::OutOfMemory { .. } => "JsOutOfMemory",
            Self::Interrupted { .. } => "JsInterrupted",
            Self::Panic { .. } => "Panic",
        }
    }

    /// The script the fault happened in.
    pub fn label(&self) -> &str {
        match self {
            Self::OutOfMemory { label }
            | Self::Interrupted { label, .. }
            | Self::Panic { label, .. } => label,
        }
    }

    /// The fault as the supervisor's, for an owner without a boundary of
    /// its own.
    pub fn to_fault(&self) -> ljos_runtime::Fault {
        match self {
            Self::OutOfMemory { .. } => ljos_runtime::Fault::JsOutOfMemory,
            Self::Interrupted { after, .. } => ljos_runtime::Fault::JsInterrupted { slice: *after },
            Self::Panic { message, .. } => ljos_runtime::Fault::Panic(message.clone().into()),
        }
    }
}

/// What a worker sends its owner, through the UI inbox.
#[derive(Clone, Debug, PartialEq)]
pub enum Delivery {
    /// The script has run (or could not, which a warning said): messages
    /// are handled from now on. Those sent before were kept, and are
    /// handled first, in order.
    Ready { id: WorkerId },
    /// What the script sent back.
    Reply { id: WorkerId, value: WorkerValue },
    /// What the script threw, or why its script or a value it sent could
    /// not be used, as one line (`file:line: Error: message`). The worker
    /// goes on.
    Warning { id: WorkerId, text: String },
    /// What the script wrote with `console.*` or `print`.
    Log {
        id: WorkerId,
        level: LogLevel,
        text: String,
    },
    /// The worker's fault ([`WorkerFault`]).
    Fault { id: WorkerId, fault: WorkerFault },
    /// The worker's thread has ended: it was stopped, its owner moved on
    /// and it handled what it had, or it panicked. Nothing more comes from
    /// it.
    Ended { id: WorkerId },
}

impl Delivery {
    pub fn id(&self) -> WorkerId {
        match self {
            Self::Ready { id }
            | Self::Reply { id, .. }
            | Self::Warning { id, .. }
            | Self::Log { id, .. }
            | Self::Fault { id, .. }
            | Self::Ended { id } => *id,
        }
    }
}

/// How loud a line a script logged is, as Qt's logging names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LogLevel {
    /// `console.log`, `console.debug`, `print`.
    Debug,
    /// `console.info`.
    Info,
    /// `console.warn`.
    Warning,
    /// `console.error`.
    Critical,
}

#[cfg(test)]
mod tests {
    use super::*;
    use ljos_runtime::Fault;

    #[test]
    fn each_fault_is_the_supervisors_of_the_same_kind() {
        let label = || "w.js".to_owned();
        let after = Duration::from_millis(250);
        assert_eq!(
            WorkerFault::OutOfMemory { label: label() }.to_fault(),
            Fault::JsOutOfMemory
        );
        assert_eq!(
            WorkerFault::Interrupted {
                label: label(),
                after
            }
            .to_fault(),
            Fault::JsInterrupted { slice: after }
        );
        assert_eq!(
            WorkerFault::Panic {
                label: label(),
                message: "boom".to_owned()
            }
            .to_fault(),
            Fault::Panic("boom".into())
        );
    }
}
