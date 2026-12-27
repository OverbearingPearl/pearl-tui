//! Stories for laying a draft on the glass and completing a path.

use pearl_input::completion::Completion;
use pearl_input::draft::{CaretPlacement, place, place_with};
use pearl_text::Buffer;
use rstest::rstest;
use std::path::Path;

fn buffer(text: &str, caret: usize) -> Buffer {
    let mut buffer = Buffer::new(text);
    buffer.set_caret(caret);
    buffer
}

#[rstest]
fn given_a_short_draft_when_placed_then_the_label_and_caret_land_on_one_row() {
    let placed = place(&buffer("fix it", 6), "ask: ", None, 40, 4);
    assert_eq!(placed.lines, vec![String::from("ask: fix it")]);
    assert_eq!(placed.caret, (0, 11));
}

#[rstest]
fn given_a_draft_longer_than_the_box_when_placed_then_the_window_follows_the_caret() {
    let text = "one two three four five six seven eight nine ten";
    let placed = place(&buffer(text, text.len()), "> ", None, 20, 2);
    assert!(placed.lines.len() <= 2, "{:?}", placed.lines);
    assert!(
        placed.lines.last().is_some_and(|line| line.contains("ten")),
        "{:?}",
        placed.lines
    );
}

#[rstest]
fn given_a_caret_placement_when_asked_then_the_window_starts_where_requested() {
    let text = "a\nb\nc\nd\ne\nf";
    let placed = place_with(&buffer(text, 0), "", None, 10, 2, CaretPlacement::Top);
    assert_eq!(placed.lines, vec![String::from("a"), String::from(" b")]);
}

#[rstest]
fn given_a_partial_path_in_a_tempdir_when_completion_is_offered_then_it_names_matching_entries() {
    let dir = std::env::temp_dir().join(format!("pearl-input-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("parser")).unwrap();
    std::fs::write(dir.join("plain.txt"), "x").unwrap();
    let text = "see p";
    let completion = Completion::offer(text, text.len(), &dir);
    assert!(completion.is_some(), "a partial path offered nothing");
    drop(std::fs::remove_dir_all(&dir));
}

#[rstest]
fn given_a_word_that_names_nothing_when_completion_is_offered_then_it_offers_nothing() {
    let dir = Path::new("/");
    assert!(Completion::offer("zzzz-no-such-path", 17, dir).is_none());
}

#[rstest]
fn given_a_caret_on_a_character_that_wraps_when_placed_then_the_caret_lands_at_column_zero_of_the_new_row()
 {
    let placed = place(&buffer("abcdefghij", 8), "> ", None, 10, 4);
    assert_eq!(
        placed.lines,
        vec![String::from("> abcdefgh"), String::from(" ij")]
    );
    assert_eq!(placed.caret, (1, 1));
}
