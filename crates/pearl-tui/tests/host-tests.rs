//! Stories for the parts of the host loop that are pure values.

use crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};
use pearl_tui::{describe_event, park};
use ratatui::layout::Rect;
use rstest::rstest;

#[rstest]
fn given_a_key_event_when_described_then_the_code_and_held_modifiers_are_named() {
    let key = KeyEvent::new(
        KeyCode::Char('q'),
        KeyModifiers::CONTROL | KeyModifiers::ALT,
    );
    assert_eq!(
        describe_event(&Event::Key(key)),
        "key Char('q') CONTROL|ALT"
    );
    let plain = KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE);
    assert_eq!(describe_event(&Event::Key(plain)), "key Enter NONE");
}

#[rstest]
fn given_paste_and_resize_when_described_then_their_size_is_named() {
    assert_eq!(
        describe_event(&Event::Paste(String::from("你好"))),
        "paste 2 chars"
    );
    assert_eq!(describe_event(&Event::Resize(80, 24)), "resize 80x24");
}

#[rstest]
fn given_a_surface_when_the_hidden_cursor_is_parked_then_it_parks_at_the_left_of_the_bottom_row() {
    assert_eq!(park(Rect::new(0, 0, 80, 24)), (0, 23));
}
