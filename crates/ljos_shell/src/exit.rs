//! What an application ended with.

use std::process::{ExitCode, Termination};

/// How an application that ran ended: with the code it gave `Qt.exit()`, 0
/// when it quit or its last window was closed.
///
/// [`run`](crate::run) returns it rather than ending the process, which is
/// the program's own to end. A `main` that returns it, by itself or in a
/// `Result`, ends the process with the code:
///
/// ```no_run
/// fn main() -> Result<ljos_shell::Exit, ljos_shell::ShellError> {
///     ljos_shell::run_headless::<()>(Default::default(), |setup| {
///         let root = setup.engine().create_from_url("Main", None, Vec::new());
///         Ok(root.map_err(|e| e.to_string())?)
///     })
/// }
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[must_use = "the application may have asked to end with a code other than 0"]
pub struct Exit(i32);

impl Exit {
    pub(crate) fn new(code: i32) -> Self {
        Self(code)
    }

    /// The code as the application gave it. What of it other programs see
    /// is the platform's: on Unix its low 8 bits.
    pub fn code(self) -> i32 {
        self.0
    }
}

impl Termination for Exit {
    fn report(self) -> ExitCode {
        match u8::try_from(self.0) {
            Ok(code) => ExitCode::from(code),
            // `ExitCode` holds no more than a byte, and Windows takes all
            // of the number.
            Err(_) => std::process::exit(self.0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_of_a_byte_is_reported_as_it_is() {
        assert_eq!(Exit::new(3).report(), ExitCode::from(3));
        assert_eq!(Exit::default().report(), ExitCode::SUCCESS);
        assert_eq!(Exit::new(-1).code(), -1);
    }
}
