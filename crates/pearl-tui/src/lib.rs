//! The generic terminal UI toolkit PEARL screens share.
//!
//! Geometry (`frame`), fitting (`fit`), markdown marks (`marks`), the
//! attribute-only palette (`style`) and the one host loop (`host`) that owns
//! the terminal lease. Nothing here knows about queues, tasks or prices; a
//! screen implements [`Host`] and paints its own state.

pub mod chooser;
pub mod fit;
pub mod flash;
pub mod frame;
pub mod host;
pub mod marks;
pub mod style;

pub use chooser::{Chooser, window};
pub use fit::{Width, char_width, set_width, width, width_of as columns};
pub use flash::Flash;
pub use frame::{Insets, Offset, Region, Surface};
pub use host::{
    BUSY_TICK, Host, Quiet, RunConfig, WHEEL_HOLD, Wheel, describe_event, is_wheel, park, run,
};
pub use style::Theme;

/// The test backend and its plain text, for stories that assert on a frame.
pub mod testkit {
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    /// A terminal that draws into memory at a fixed size.
    pub fn test_terminal(width: u16, height: u16) -> Terminal<TestBackend> {
        Terminal::new(TestBackend::new(width, height)).expect("test backend")
    }

    /// The cells of a drawn frame as rows of text, one line per row.
    pub fn buffer_text(terminal: &Terminal<TestBackend>, width: u16, height: u16) -> String {
        let buffer = terminal.backend().buffer().clone();
        let mut out = String::new();
        for y in 0..height {
            for x in 0..width {
                out.push_str(buffer[(x, y)].symbol());
            }
            out.push('\n');
        }
        out
    }
}
