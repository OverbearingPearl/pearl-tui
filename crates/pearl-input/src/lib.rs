//! Text input for pearl screens: a buffer laid out on the glass and a
//! completion over the filesystem it names.
//!
//! The words, the caret and the editing keys live in `pearl-text`,
//! `pearl-emacs` and `pearl-vim`; what is here is the presentation half: how
//! a buffer becomes rows, where the label and caret go, which row is
//! windowed into view, and what completion is offered while typing.

pub mod completion;
pub mod draft;

pub use completion::Completion;
pub use draft::{
    CaretPlacement, Placed, cell_of, cell_width, char_at, place, place_editor, place_with,
};
