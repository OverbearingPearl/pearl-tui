//! A short-lived "this just changed" marker shared by TUI screens.

use std::time::{Duration, Instant};

/// Remembers the last key that changed and for how long it should flash.
#[derive(Debug, Clone)]
pub struct Flash {
    at: Option<(String, Instant)>,
    span: Duration,
}

impl Default for Flash {
    fn default() -> Self {
        Self {
            at: None,
            span: Duration::from_secs(1),
        }
    }
}

impl Flash {
    pub fn with_span(span: Duration) -> Self {
        Self { at: None, span }
    }

    /// Start flashing `key` for the configured span.
    pub fn flash(&mut self, key: impl Into<String>) {
        self.at = Some((key.into(), Instant::now()));
    }

    /// The key still inside its flash span, if any.
    pub fn active(&self) -> Option<&str> {
        self.at
            .as_ref()
            .filter(|(_, at)| at.elapsed() < self.span)
            .map(|(key, _)| key.as_str())
    }

    pub fn is_active(&self, key: &str) -> bool {
        self.active() == Some(key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flash_marks_only_the_named_key_and_expires() {
        let mut flash = Flash::with_span(Duration::from_millis(20));
        flash.flash("model");
        assert!(flash.is_active("model"));
        assert!(!flash.is_active("effort"));
        std::thread::sleep(Duration::from_millis(30));
        assert!(!flash.is_active("model"));
    }
}
