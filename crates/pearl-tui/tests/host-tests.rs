//! Stories for the parts of the host loop that are pure values.

use std::time::{Duration, Instant};

use crossterm::event::{
    Event, KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use pearl_tui::{WHEEL_HOLD, Wheel, describe_event, is_wheel, park};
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

fn wheel_notch(kind: MouseEventKind, column: u16, row: u16) -> MouseEvent {
    MouseEvent {
        kind,
        column,
        row,
        modifiers: KeyModifiers::NONE,
    }
}

#[rstest]
fn given_a_wheel_notch_when_held_then_it_waits_the_hold_before_it_is_owed_a_frame() {
    let at = Instant::now();
    let mut wheel = Wheel::default();
    wheel.push(at, wheel_notch(MouseEventKind::ScrollDown, 4, 4));
    assert!(wheel.waiting(), "a notch is waiting for its frame");
    assert!(!wheel.ready(at), "the notch is not owed a frame yet");
    assert!(!wheel.ready(at + WHEEL_HOLD - Duration::from_millis(1)));
    assert_eq!(wheel.left(at), Some(WHEEL_HOLD));
    assert!(wheel.ready(at + WHEEL_HOLD));
}

#[rstest]
fn given_a_burst_of_notches_when_held_then_only_the_last_one_is_drawn() {
    let at = Instant::now();
    let mut wheel = Wheel::default();
    wheel.push(at, wheel_notch(MouseEventKind::ScrollUp, 1, 1));
    let last = at + Duration::from_millis(3);
    wheel.push(last, wheel_notch(MouseEventKind::ScrollDown, 9, 9));
    assert_eq!(
        wheel.left(at),
        Some(WHEEL_HOLD),
        "a second notch does not push the frame away"
    );
    let drawn = wheel.take();
    assert_eq!(
        drawn,
        Some(wheel_notch(MouseEventKind::ScrollDown, 9, 9)),
        "the notch that was superseded is abandoned, not replayed"
    );
    assert!(!wheel.waiting());
    assert_eq!(wheel.take(), None, "a notch is drawn once");
}

#[rstest]
fn given_a_drawn_notch_when_the_next_one_arrives_then_it_is_held_from_then() {
    let at = Instant::now();
    let mut wheel = Wheel::default();
    wheel.push(at, wheel_notch(MouseEventKind::ScrollDown, 2, 2));
    wheel.take();
    let later = at + Duration::from_millis(1);
    wheel.push(later, wheel_notch(MouseEventKind::ScrollUp, 3, 3));
    assert_eq!(
        wheel.left(later),
        Some(WHEEL_HOLD),
        "the hold starts again for the notch arrived after the frame"
    );
}

#[rstest]
fn given_a_mouse_event_then_only_a_wheel_notch_counts_as_the_wheel() {
    assert!(is_wheel(wheel_notch(MouseEventKind::ScrollUp, 0, 0)));
    assert!(is_wheel(wheel_notch(MouseEventKind::ScrollDown, 0, 0)));
    assert!(!is_wheel(wheel_notch(
        MouseEventKind::Down(MouseButton::Left),
        0,
        0
    )));
    assert!(!is_wheel(wheel_notch(MouseEventKind::Moved, 0, 0)));
}
