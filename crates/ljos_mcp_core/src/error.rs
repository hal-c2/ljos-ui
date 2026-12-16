use serde_json::{Value, json};

/// Short machine-readable error codes (§19.4). Tool failures are tool results
/// with `isError`, never protocol errors, so the model can read and act on them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorCode {
    StaleRef,
    NotFound,
    Ambiguous,
    Busy,
    NotActionable,
    Timeout,
    CapabilityDenied,
    AppFaulted,
    /// The application's person did not allow a call of a tool that asks
    /// them first, or could not be asked in time.
    ConsentDenied,
    // Authoring-side codes the inspector list does not cover.
    InvalidArgument,
    /// The tool exists but its backing component is not wired in this build.
    Unavailable,
    /// A path escaped the project root.
    PathDenied,
    /// A source file the tool must read as QML does not parse.
    Syntax,
    /// An edit was refused because the text it gives would not parse.
    WouldBreak,
    /// A request the tool understands but cannot carry out yet.
    Unsupported,
    Internal,
}

impl ErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            ErrorCode::StaleRef => "stale_ref",
            ErrorCode::NotFound => "not_found",
            ErrorCode::Ambiguous => "ambiguous",
            ErrorCode::Busy => "busy",
            ErrorCode::NotActionable => "not_actionable",
            ErrorCode::Timeout => "timeout",
            ErrorCode::CapabilityDenied => "capability_denied",
            ErrorCode::AppFaulted => "app_faulted",
            ErrorCode::ConsentDenied => "consent_denied",
            ErrorCode::InvalidArgument => "invalid_argument",
            ErrorCode::Unavailable => "unavailable",
            ErrorCode::PathDenied => "path_denied",
            ErrorCode::Syntax => "syntax",
            ErrorCode::WouldBreak => "would_break",
            ErrorCode::Unsupported => "unsupported",
            ErrorCode::Internal => "internal",
        }
    }

    /// The code `word` names: what a client reads back from an answer.
    pub fn of(word: &str) -> Option<ErrorCode> {
        [
            ErrorCode::StaleRef,
            ErrorCode::NotFound,
            ErrorCode::Ambiguous,
            ErrorCode::Busy,
            ErrorCode::NotActionable,
            ErrorCode::Timeout,
            ErrorCode::CapabilityDenied,
            ErrorCode::AppFaulted,
            ErrorCode::ConsentDenied,
            ErrorCode::InvalidArgument,
            ErrorCode::Unavailable,
            ErrorCode::PathDenied,
            ErrorCode::Syntax,
            ErrorCode::WouldBreak,
            ErrorCode::Unsupported,
            ErrorCode::Internal,
        ]
        .into_iter()
        .find(|code| code.as_str() == word)
    }
}

#[derive(Clone, Debug, PartialEq, thiserror::Error)]
#[error("{}: {message}", code.as_str())]
pub struct SurfaceError {
    pub code: ErrorCode,
    pub message: String,
    pub details: Option<Value>,
}

impl SurfaceError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            details: None,
        }
    }

    #[must_use]
    pub fn with_details(mut self, details: Value) -> Self {
        self.details = Some(details);
        self
    }

    pub fn invalid_argument(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::InvalidArgument, message)
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::NotFound, message)
    }

    pub fn unavailable(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::Unavailable, message)
    }

    /// The structured body of an error result: always a JSON object.
    pub fn to_value(&self) -> Value {
        let mut error = json!({ "code": self.code.as_str(), "message": self.message });
        if let Some(details) = &self.details {
            error["details"] = details.clone();
        }
        json!({ "error": error })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // A client reads the code back from the word: one missing from `of`
    // would be read as no code at all.
    #[test]
    fn a_refused_consent_is_read_back_as_its_code() {
        let word = ErrorCode::ConsentDenied.as_str();
        assert_eq!(word, "consent_denied");
        assert_eq!(ErrorCode::of(word), Some(ErrorCode::ConsentDenied));
    }
}
