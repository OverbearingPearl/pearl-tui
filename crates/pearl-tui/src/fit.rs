//! fit --- what a narrow window keeps, and what it admits it dropped.
//!
//! A row cut mid-word is worse than a row with fewer items: `ctx` without its
//! number and `b b` without its key look like readings and are not. So a row
//! yields whole items, in order of importance, and says that it yielded.
//!
//! Every measurement here is in display columns, not characters: a title
//! written in Chinese draws two cells per character, and a row fitted by
//! counting characters runs past the glass and is clipped by the terminal
//! without a mark -- see ADR 21.

use std::sync::OnceLock;

pub use pearl_terminal::Width;
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

/// How wide the terminal draws an East Asian Ambiguous character such as
/// `╭`, `─` and `│`. `unicode-width` counts one column; a Chinese Windows
/// console set to ambiguous-wide draws two, and a row laid out by counting
/// the narrow width drifts left and leaves the previous frame showing.
///
/// The width is settled once for the process: `PEARL_AMBIGUOUS_WIDTH=narrow|
/// wide` when the person set it, otherwise the narrow default. A screen that
/// measured the terminal (`pearl_terminal::probe().width()`) hands the answer
/// to [`set_width`] before the first frame.
static WIDTH: OnceLock<Width> = OnceLock::new();

pub fn width() -> Width {
    *WIDTH.get_or_init(|| {
        pearl_terminal::width_override(std::env::var(pearl_terminal::WIDTH_ENV).ok().as_deref())
            .unwrap_or(Width::Narrow)
    })
}

/// Settle the ambiguous width for this process, as the probe measured it.
pub fn set_width(width: Width) {
    let _ = WIDTH.set(width);
}

/// How many columns one character takes on the glass.
pub fn char_width(c: char) -> usize {
    match width() {
        Width::Narrow => UnicodeWidthChar::width(c).unwrap_or(0),
        Width::Wide => UnicodeWidthChar::width_cjk(c).unwrap_or(0),
    }
}

/// How many columns a piece of text takes on the glass.
pub fn width_of(text: &str) -> usize {
    match width() {
        Width::Narrow => UnicodeWidthStr::width(text),
        Width::Wide => UnicodeWidthStr::width_cjk(text),
    }
}

/// Join as many whole items as fit, least important last. When any are dropped
/// the row ends with `…`, because a silently shortened row claims to be whole.
pub fn fit(items: &[String], width: usize, sep: &str) -> String {
    let mut out = String::new();
    let mut dropped = false;
    for (i, item) in items.iter().enumerate() {
        let piece = if i == 0 {
            item.clone()
        } else {
            format!("{sep}{item}")
        };
        // Room for the marker is reserved from the first item on, so admitting
        // the drop never pushes the row over the edge itself.
        let reserve = if i + 1 < items.len() { 1 } else { 0 };
        if width_of(&out) + width_of(&piece) + reserve > width {
            dropped = true;
            break;
        }
        out.push_str(&piece);
    }
    if dropped {
        out.push('…');
    }
    out
}

/// One item of a row and how much the row needs it when the width runs out.
///
/// `rank` is the whole of the ordering: the highest rank is admitted first and
/// the lowest is the one that goes. Items of the same rank keep the row's own
/// order and lose their rightmost first, which is how a row of one kind of item
/// already behaves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Worth<'a> {
    pub text: &'a str,
    pub rank: u8,
}

impl<'a> Worth<'a> {
    /// An item and the rank that says when it yields.
    pub const fn new(text: &'a str, rank: u8) -> Self {
        Self { text, rank }
    }
}

/// Join whole items by worth, printing them in the order they were given.
///
/// [`fit`] drops a suffix, which is right for a row written in reading order
/// where what comes last is least needed. A header is not: its items are
/// grouped the way a hand learns them, and the one that must survive a narrow
/// window is rarely the one at its head. So the row is fitted here by rank
/// instead: whole items are given up from the least needed end of the ladder,
/// one at a time, until the rest fits. The highest rank is therefore the last
/// to go and the only one a window too narrow for anything else still shows.
///
/// Giving up one item at a time rather than packing the room by rank is what
/// keeps a wider window from showing less. Packing admits whatever fits in the
/// room left, so a wide item of middling rank can take the room a narrow one
/// of higher rank had; widening the window then loses a reading, which is a
/// thing a human reads as a bug and is right to.
///
/// What survives keeps its own place, so the row reads the same way at every
/// width. The second value says whether the row came out whole: a caller that
/// sets something against the row's far edge needs to know whether it still
/// has a far edge that is its own.
///
/// One `…` closes the row when anything was dropped, because a row that prints
/// only what it could keep claims to be whole.
pub fn fit_worth(items: &[Worth<'_>], width: usize, sep: &str) -> (String, bool) {
    let sep_w = width_of(sep);
    let widths: Vec<usize> = items.iter().map(|item| width_of(item.text)).collect();
    let join = |kept: &[bool]| {
        let mut out = String::new();
        let mut first = true;
        for (i, item) in items.iter().enumerate() {
            if !kept[i] {
                continue;
            }
            if !std::mem::take(&mut first) {
                out.push_str(sep);
            }
            out.push_str(item.text);
        }
        out
    };
    let measure = |kept: &[bool]| -> usize {
        let mut n = 0usize;
        let mut used = 0usize;
        for (i, w) in widths.iter().enumerate() {
            if !kept[i] {
                continue;
            }
            used += *w;
            n += 1;
        }
        used + sep_w * n.saturating_sub(1)
    };
    // The drop order is the ladder from the bottom, and the rightmost of two
    // items of one rank, which is the end a row of one kind of item already
    // loses.
    let mut drop_order: Vec<usize> = (0..items.len()).collect();
    drop_order.sort_by(|&a, &b| items[a].rank.cmp(&items[b].rank).then(b.cmp(&a)));
    let mut kept = vec![true; items.len()];
    let mut dropped = false;
    for &i in &drop_order {
        // Room for the mark that names the cut is paid for before the row is
        // called fitted, so admitting the drop never pushes the row past the
        // edge it is already standing on.
        if measure(&kept) + usize::from(dropped) <= width {
            break;
        }
        kept[i] = false;
        dropped = true;
    }
    let mut out = join(&kept);
    if dropped && measure(&kept) + 1 <= width {
        out.push('…');
    }
    (out, !dropped)
}

/// Fit everything but a tail that must survive: the keys for help and for
/// leaving are not something a narrow window may drop.
pub fn fit_keeping(items: &[String], width: usize, sep: &str, tail: &str) -> String {
    let room = width.saturating_sub(width_of(tail));
    let head = fit(items, room, sep);
    format!("{head}{tail}")
}

/// The beginning of one piece of text, cut where the glass ends.
///
/// No room is no text. The mark that says something was cut costs a column of
/// its own, and spending one column on a mark in a place where there was no
/// column is how a four-column window took the screen down.
pub fn head(text: &str, room: usize) -> String {
    if room == 0 {
        return String::new();
    }
    if width_of(text) <= room {
        return text.to_string();
    }
    let keep = room.saturating_sub(1);
    let mut out = String::new();
    for c in text.chars() {
        let w = char_width(c);
        if width_of(&out) + w > keep {
            break;
        }
        out.push(c);
    }
    out.push('…');
    out
}

/// The end of one piece of text, cut where the glass begins. What a human is
/// typing is worth seeing at the end of the line, not at the start of it.
pub fn tail(text: &str, room: usize) -> String {
    if room == 0 {
        return String::new();
    }
    if width_of(text) <= room {
        return text.to_string();
    }
    let keep = room.saturating_sub(1);
    let mut taken: Vec<char> = Vec::new();
    let mut held = 0;
    for c in text.chars().rev() {
        let w = char_width(c);
        if held + w > keep {
            break;
        }
        held += w;
        taken.push(c);
    }
    let tail: String = taken.into_iter().rev().collect();
    format!("…{tail}")
}

/// Both ends of one piece of text, cut where the glass begins.
///
/// A note about a command begins with the tool that ran it and ends with what
/// the command did, and the head of it alone is often the same forty
/// characters every round: what is worth keeping is the shape of the whole,
/// not its left edge.
///
/// The head yields in whole words. A cut that leaves `bas` where `bash` was
/// spends a column on a fragment of a name, and the column it spends is the
/// column the end of the command needed: `bash …nd_on` names neither the
/// program nor the work. When even the first word is longer than the room the
/// head has, the word is cut hard -- a row narrow enough to hold no whole word
/// still has to say something.
pub fn middle(text: &str, room: usize) -> String {
    if room == 0 {
        return String::new();
    }
    if width_of(text) <= room {
        return text.to_string();
    }
    let keep = room.saturating_sub(1);
    let head_room = keep / 2;
    let head = whole_words(text, head_room);
    let head_width = width_of(&head);
    let tail_room = keep - head_width;
    let mut taken: Vec<char> = Vec::new();
    let mut held = 0;
    for c in text.chars().rev() {
        let w = char_width(c);
        if held + w > tail_room {
            break;
        }
        held += w;
        taken.push(c);
    }
    let tail: String = taken.into_iter().rev().collect();
    format!("{head}\u{2026}{tail}")
}

/// The opening of `text`, back to the last whole word that fits `room`.
///
/// Whitespace is where words end, and the space that ended the last whole word
/// is not kept: it would stand against the mark that says the middle is gone.
/// A text with no word ending inside the room -- one long name, or a word the
/// room cannot hold -- is cut where the room ends, because there is no
/// boundary to retreat to.
fn whole_words(text: &str, room: usize) -> String {
    let mut held = 0;
    let mut boundary: Option<usize> = None;
    for (at, c) in text.char_indices() {
        let w = char_width(c);
        if held + w > room {
            break;
        }
        held += w;
        if c.is_whitespace() {
            boundary = Some(at);
        }
    }
    if let Some(at) = boundary {
        return text[..at].trim_end().to_string();
    }
    let mut out = String::new();
    let mut held = 0;
    for c in text.chars() {
        let w = char_width(c);
        if held + w > room {
            break;
        }
        held += w;
        out.push(c);
    }
    out
}

/// A prompt keeps its label and yields the middle of what is typed: the label
/// says which act is being typed, and the end of the line is where the typing
/// is. A prompt that hides the label is a prompt you have to leave to identify.
pub fn label_keeping(label: &str, body: &str, width: usize) -> String {
    let room = width.saturating_sub(width_of(label));
    format!("{label}{}", tail(body, room))
}

/// Shorten a path from the left, keeping the tail: the last components are what
/// identify the directory, and a prefix of `~/Projects/…` identifies nothing.
pub fn tail_path(path: &str, width: usize) -> String {
    tail(path, width)
}
