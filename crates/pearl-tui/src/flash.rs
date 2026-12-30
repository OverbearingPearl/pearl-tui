//! A short-lived "this just changed" marker shared by TUI screens.

use std::time::{Duration, Instant};

/// How long a flash stays lit on each blink unless told otherwise.
pub const LIT: Duration = Duration::from_secs(1);

/// How long a flash stays dark between two blinks unless told otherwise.
pub const GAP: Duration = Duration::from_millis(500);

/// How many times a flash blinks unless told otherwise.
pub const BLINKS: u32 = 3;

/// Remembers the last key that changed and how it blinks across its life.
#[derive(Debug, Clone)]
pub struct Flash {
    at: Option<(String, Instant)>,
    lit: Duration,
    gap: Duration,
    blinks: u32,
}

impl Default for Flash {
    fn default() -> Self {
        Self {
            at: None,
            lit: LIT,
            gap: GAP,
            blinks: BLINKS,
        }
    }
}

impl Flash {
    /// A flash that lights once for the whole `span`, with no dark beat.
    pub fn with_span(span: Duration) -> Self {
        Self {
            at: None,
            lit: span,
            gap: Duration::ZERO,
            blinks: 1,
        }
    }

    /// A flash of `blinks` beats, each lit for `lit`, with `gap` dark
    /// between one beat and the next.
    pub fn with_beats(lit: Duration, gap: Duration, blinks: u32) -> Self {
        Self {
            at: None,
            lit,
            gap,
            blinks: blinks.max(1),
        }
    }

    /// Start blinking `key`.
    pub fn flash(&mut self, key: impl Into<String>) {
        self.at = Some((key.into(), Instant::now()));
    }

    /// The key still inside its flash life, whether lit or between blinks.
    pub fn running(&self) -> Option<&str> {
        self.at
            .as_ref()
            .filter(|(_, at)| at.elapsed() < self.span())
            .map(|(key, _)| key.as_str())
    }

    /// The key on a lit beat of its flash, if it is lit now.
    ///
    /// Every beat stays lit for `lit`, with `gap` dark before the next beat.
    /// A three-blink flash of one-second beats and half-second gaps therefore
    /// lives four seconds instead of squeezing its blinks into one.
    pub fn active(&self) -> Option<&str> {
        let (key, at) = self.at.as_ref()?;
        lit_at(at.elapsed(), self.lit, self.gap, self.blinks).then_some(key.as_str())
    }

    pub fn is_active(&self, key: &str) -> bool {
        self.active() == Some(key)
    }

    /// How long the flash lives in all: every lit beat plus the gaps between.
    pub fn span(&self) -> Duration {
        let lit = self.lit.as_nanos();
        let gap = self.gap.as_nanos();
        let blinks = u128::from(self.blinks.max(1));
        Duration::from_nanos((blinks * lit + (blinks - 1) * gap) as u64)
    }

    /// How long until the flash next flips between lit and dark, or ends.
    /// `None` when nothing is flashing.
    pub fn next_wake(&self) -> Option<Duration> {
        let (_, at) = self.at.as_ref()?;
        let now = at.elapsed().as_nanos();
        let total = self.span().as_nanos();
        if now >= total {
            return None;
        }
        let lit = self.lit.as_nanos();
        let cycle = lit + self.gap.as_nanos();
        let phase = now % cycle;
        let until = if phase < lit {
            lit - phase
        } else {
            cycle - phase
        };
        let remaining = total - now;
        Some(Duration::from_nanos(
            until.min(remaining).max(1_000_000) as u64
        ))
    }
}

fn lit_at(elapsed: Duration, lit: Duration, gap: Duration, blinks: u32) -> bool {
    let lit = lit.as_nanos();
    let gap = gap.as_nanos();
    let cycle = lit + gap;
    if cycle == 0 {
        return false;
    }
    let now = elapsed.as_nanos();
    let blinks = u128::from(blinks.max(1));
    let total = blinks * lit + (blinks - 1) * gap;
    if now >= total {
        return false;
    }
    let beat = now / cycle;
    beat < blinks && now % cycle < lit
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
    fn a_flash_blinks_three_times_with_a_second_lit_and_half_a_second_dark() {
        assert_eq!(BLINKS, 3, "a flash blinks three times");
        assert_eq!(LIT, Duration::from_secs(1));
        assert_eq!(GAP, Duration::from_millis(500));
        let flash = Flash::default();
        assert_eq!(flash.span(), Duration::from_secs(4));

        let lit = |ms: u64| lit_at(Duration::from_millis(ms), LIT, GAP, BLINKS);
        for (ms, want) in [
            (0, true),
            (999, true),
            (1000, false),
            (1499, false),
            (1500, true),
            (2499, true),
            (2500, false),
            (2999, false),
            (3000, true),
            (3999, true),
            (4000, false),
        ] {
            assert_eq!(lit(ms), want, "at {ms} ms");
        }

        let mut beats = 0;
        let mut was = false;
        for ms in 0..4000u64 {
            let on = lit(ms);
            if on && !was {
                beats += 1;
            }
            was = on;
        }
        assert_eq!(beats, 3, "the flash did not blink three times");
    }

    #[test]
    fn next_wake_names_each_edge_and_then_stops() {
        let mut flash =
            Flash::with_beats(Duration::from_millis(300), Duration::from_millis(150), 3);
        assert_eq!(flash.next_wake(), None, "nothing flashing asks for no wake");
        flash.flash("model");
        let first = flash.next_wake().expect("a live flash wants a wake");
        assert!(
            first > Duration::from_millis(250) && first <= Duration::from_millis(300),
            "the first wake is the end of the lit beat: {first:?}"
        );
        assert!(flash.running().is_some());
        std::thread::sleep(Duration::from_millis(320));
        assert!(!flash.is_active("model"), "the flash did not go dark");
        let next = flash.next_wake().expect("a dark beat still wants a wake");
        assert!(
            next <= Duration::from_millis(150),
            "the next wake is the start of the next lit beat: {next:?}"
        );
        std::thread::sleep(Duration::from_millis(1_000));
        assert_eq!(flash.next_wake(), None, "an expired flash asks for no wake");
    }

    #[test]
    fn a_single_span_flash_stays_lit_for_the_whole_span() {
        let mut flash = Flash::with_span(Duration::from_millis(40));
        flash.flash("model");
        std::thread::sleep(Duration::from_millis(20));
        assert!(
            flash.is_active("model"),
            "the single span flash went dark early"
        );
        std::thread::sleep(Duration::from_millis(30));
        assert!(!flash.is_active("model"));
    }
}
