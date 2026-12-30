//! A short-lived "this just changed" marker shared by TUI screens.

use std::time::{Duration, Instant};

/// How many times a flash blinks inside its span unless told otherwise.
pub const BLINKS: u32 = 3;

/// Remembers the last key that changed and for how long it should blink.
#[derive(Debug, Clone)]
pub struct Flash {
    at: Option<(String, Instant)>,
    span: Duration,
    blinks: u32,
}

impl Default for Flash {
    fn default() -> Self {
        Self {
            at: None,
            span: Duration::from_secs(1),
            blinks: BLINKS,
        }
    }
}

impl Flash {
    pub fn with_span(span: Duration) -> Self {
        Self {
            at: None,
            span,
            blinks: BLINKS,
        }
    }

    pub fn with_blinks(span: Duration, blinks: u32) -> Self {
        Self {
            at: None,
            span,
            blinks: blinks.max(1),
        }
    }

    /// Start blinking `key` for the configured span.
    pub fn flash(&mut self, key: impl Into<String>) {
        self.at = Some((key.into(), Instant::now()));
    }

    /// The key still inside its flash span, whether lit or between blinks.
    pub fn running(&self) -> Option<&str> {
        self.at
            .as_ref()
            .filter(|(_, at)| at.elapsed() < self.span)
            .map(|(key, _)| key.as_str())
    }

    /// The key on a lit beat of its flash, if it is lit now.
    ///
    /// The span is cut into `blinks` equal cycles and each cycle is lit for
    /// its first half and dark for its second, so a one-second flash blinks
    /// three times instead of sitting inverted for the whole second.
    pub fn active(&self) -> Option<&str> {
        let (key, at) = self.at.as_ref()?;
        let elapsed = at.elapsed();
        lit(elapsed, self.span, self.blinks).then_some(key.as_str())
    }

    pub fn is_active(&self, key: &str) -> bool {
        self.active() == Some(key)
    }

    /// How long until the flash next flips between lit and dark, or ends.
    /// `None` when nothing is flashing.
    pub fn next_wake(&self) -> Option<Duration> {
        let (_, at) = self.at.as_ref()?;
        let elapsed = at.elapsed();
        if elapsed >= self.span {
            return None;
        }
        let cycle = cycle(span_nanos(self.span), self.blinks);
        let half = cycle / 2;
        let now = span_nanos(elapsed);
        let phase = now % cycle;
        let until = if phase < half {
            half - phase
        } else {
            cycle - phase
        };
        let remaining = span_nanos(self.span) - now;
        Some(Duration::from_nanos(
            until.min(remaining).max(1_000_000) as u64
        ))
    }
}

fn span_nanos(span: Duration) -> u128 {
    span.as_nanos()
}

fn cycle(span: u128, blinks: u32) -> u128 {
    let blinks = u128::from(blinks.max(1));
    (span / blinks).max(1)
}

fn lit(elapsed: Duration, span: Duration, blinks: u32) -> bool {
    let span = span.as_nanos();
    let now = elapsed.as_nanos();
    if now >= span {
        return false;
    }
    let cycle = cycle(span, blinks);
    now % cycle < cycle / 2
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

    #[test]
    fn a_flash_blinks_three_times_inside_its_span() {
        let span = Duration::from_millis(900);
        let blinks = BLINKS;
        let one = Duration::from_millis(300);
        assert_eq!(blinks, 3, "a flash blinks three times");
        assert_eq!(cycle(span.as_nanos(), blinks), one.as_nanos());
        let mut beats = 0;
        let mut was = false;
        for ms in 0..900u64 {
            let on = lit(Duration::from_millis(ms), span, blinks);
            if on && !was {
                beats += 1;
            }
            was = on;
        }
        assert_eq!(beats, 3, "the flash did not blink three times");
        assert!(
            !lit(span, span, blinks),
            "a flash must be dark once it ends"
        );
    }

    #[test]
    fn next_wake_names_each_blink_edge_and_then_stops() {
        let mut flash = Flash::with_blinks(Duration::from_millis(300), 3);
        assert_eq!(flash.next_wake(), None, "nothing flashing asks for no wake");
        flash.flash("model");
        let first = flash.next_wake().expect("a live flash wants a wake");
        assert!(first <= Duration::from_millis(60), "{first:?}");
        assert!(first > Duration::ZERO, "{first:?}");
        assert!(flash.running().is_some());
        std::thread::sleep(Duration::from_millis(320));
        assert_eq!(flash.next_wake(), None, "an expired flash asks for no wake");
    }
}
