use std::error::Error;

/// The error's own text and, after it, what every error underneath says: the line for the log, never for the window.
pub fn with_causes(error: &dyn Error) -> String {
    match causes_of(error) {
        Some(causes) => format!("{error}: {causes}"),
        None => error.to_string(),
    }
}

/// What every error underneath this one says, the nearest first. `None` for an error with nothing underneath.
pub fn causes_of(error: &dyn Error) -> Option<String> {
    let mut causes = Vec::new();
    let mut cause = error.source();
    while let Some(error) = cause {
        causes.push(error.to_string());
        cause = error.source();
    }
    (!causes.is_empty()).then(|| causes.join(": "))
}

/// Writes a failure the window is about to be told into the log, with its causes. One without a cause says everything in the sentence the player reads, so it is left out.
pub fn log_causes(error: &dyn Error) {
    if let Some(line) = line_for_log(error) {
        log::warn!("{line}");
    }
}

fn line_for_log(error: &dyn Error) -> Option<String> {
    causes_of(error).map(|causes| format!("{error}: {causes}"))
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
