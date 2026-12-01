use std::{error::Error, fmt::Display};

// Generic, never `&dyn Error`: an error handed over as a trait object keeps the Debug code of its type and of every type that code prints, 178 kB of the release build.

/// The error's own text and, after it, what every error underneath says: the line for the log, never for the window.
pub fn with_causes<E: Error>(error: &E) -> String {
    match error.source() {
        Some(cause) => joined(error, cause),
        None => error.to_string(),
    }
}

/// What every error underneath this one says, the nearest first. `None` for an error with nothing underneath.
pub fn causes_of<E: Error>(error: &E) -> Option<String> {
    error.source().map(chain_from)
}

/// Writes a failure the window is about to be told into the log, with its causes. One without a cause says everything in the sentence the player reads, so it is left out.
pub fn log_causes<E: Error>(error: &E) {
    if let Some(line) = line_for_log(error) {
        warn(&line);
    }
}

fn line_for_log<E: Error>(error: &E) -> Option<String> {
    error.source().map(|cause| joined(error, cause))
}

fn joined(sentence: &dyn Display, cause: &dyn Error) -> String {
    format!("{sentence}: {}", chain_from(cause))
}

fn chain_from(first: &dyn Error) -> String {
    let mut causes = first.to_string();
    let mut cause = first.source();
    while let Some(error) = cause {
        causes.push_str(": ");
        causes.push_str(&error.to_string());
        cause = error.source();
    }
    causes
}

#[inline(never)]
fn warn(line: &str) {
    log::warn!("{line}");
}

#[cfg(test)]
mod tests {
    use std::io;

    use super::*;

    #[derive(Debug, thiserror::Error)]
    enum Failed {
        #[error("The backup could not be made.")]
        BackUp(#[source] Wrapped),
        #[error("There is no such world.")]
        Unknown,
    }

    #[derive(Debug, thiserror::Error)]
    #[error("the zip could not be written")]
    struct Wrapped(#[source] io::Error);

    #[test]
    fn causes_are_listed_after_the_message_down_to_the_last() {
        let error = Failed::BackUp(Wrapped(io::Error::other("no space left on device")));
        assert_eq!(
            with_causes(&error),
            "The backup could not be made.: the zip could not be written: no space left on device"
        );
        assert_eq!(
            causes_of(&error).as_deref(),
            Some("the zip could not be written: no space left on device")
        );
        assert_eq!(with_causes(&Failed::Unknown), "There is no such world.");
        assert_eq!(causes_of(&Failed::Unknown), None);
    }

    #[test]
    fn only_a_failure_with_a_cause_gets_a_line_in_the_log() {
        let error = Failed::BackUp(Wrapped(io::Error::other("no space left on device")));
        assert_eq!(line_for_log(&error), Some(with_causes(&error)));
        assert_eq!(line_for_log(&Failed::Unknown), None);
    }
}
