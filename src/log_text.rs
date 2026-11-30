/// Text from the network must not be able to change the shape of a log line.
///
/// A User-Agent, an API error body or a track title can carry newlines and
/// ANSI escapes; written to a log raw, they forge entries or drive the
/// operator's terminal. Dropping control characters keeps one event on one
/// line, and the cap stops a single value from flooding the log.
pub(crate) fn log_safe(value: &str) -> String {
    value
        .chars()
        .filter(|c| !c.is_control())
        .take(120)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_newline_and_escape_when_sanitizing_then_one_plain_line_remains() {
        assert_eq!(log_safe("ok\nERROR forged\x1b[2J"), "okERROR forged[2J");
    }

    #[test]
    fn given_long_value_when_sanitizing_then_capped() {
        assert_eq!(log_safe(&"a".repeat(500)).len(), 120);
    }

    #[test]
    fn given_plain_value_when_sanitizing_then_unchanged() {
        assert_eq!(log_safe("Funkstrom / 128 kbps"), "Funkstrom / 128 kbps");
    }
}
