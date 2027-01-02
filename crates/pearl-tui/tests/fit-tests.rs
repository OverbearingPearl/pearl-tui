//! Stories for fitting text to the glass without counting cells wrong.

use pearl_tui::fit::{
    Worth, fit, fit_keeping, fit_worth, head, label_keeping, middle, tail, tail_path, width_of,
};
use rstest::rstest;

#[rstest]
fn given_chinese_text_when_measured_then_each_character_counts_two_columns() {
    assert_eq!(width_of("中文"), 4);
    assert_eq!(width_of("a中b"), 4);
}

#[rstest]
fn given_more_items_than_fit_when_fitted_then_whole_items_stay_and_the_drop_is_named() {
    let items = vec![
        String::from("a add"),
        String::from("s steer"),
        String::from("q quit"),
    ];
    let row = fit(&items, 12, "  ");
    assert!(row.contains("a add"), "{row}");
    assert!(row.ends_with('…'), "{row}");
    assert!(width_of(&row) <= 12, "{row}");
    assert!(!row.contains("quit"), "{row}");
}

#[rstest]
fn given_a_tail_that_must_survive_when_fitted_then_the_tail_is_kept() {
    let items = vec![String::from("a add"), String::from("s steer")];
    let row = fit_keeping(&items, 14, "  ", "  q quit");
    assert!(row.ends_with("q quit"), "{row}");
    assert!(width_of(&row) <= 14, "{row}");
}

#[rstest]
fn given_a_long_text_when_head_tail_or_middle_is_taken_then_each_fits_and_names_the_cut() {
    let text = "bash cargo test --workspace --offline";
    for out in [head(text, 12), tail(text, 12), middle(text, 12)] {
        assert!(width_of(&out) <= 12, "{out:?}");
        assert!(out.contains('…'), "{out:?}");
    }
    assert!(tail(text, 12).ends_with("offline"), "{}", tail(text, 12));
}

#[rstest]
fn given_zero_room_when_cut_then_nothing_is_returned() {
    assert_eq!(head("anything", 0), "");
    assert_eq!(tail("anything", 0), "");
    assert_eq!(middle("anything", 0), "");
}

#[rstest]
fn given_a_label_and_a_long_body_when_fitted_then_the_label_stays_and_the_end_of_the_body_does() {
    let row = label_keeping(
        "steer: ",
        "make the parser handle full-width punctuation",
        24,
    );
    assert!(row.starts_with("steer: "), "{row}");
    assert!(width_of(&row) <= 24, "{row}");
    assert!(row.contains('…'), "{row}");
    assert!(
        row.ends_with("punctuation") || width_of(&row) == 24,
        "{row}"
    );
}

#[rstest]
fn given_a_deep_path_when_tail_path_is_taken_then_the_last_components_survive() {
    let out = tail_path("/Users/me/Projects/rust/pearl-agent", 20);
    assert!(out.starts_with('…'), "{out}");
    assert!(out.ends_with("pearl-agent"), "{out}");
    assert!(width_of(&out) <= 20, "{out}");
}

#[rstest]
fn given_one_character_when_measured_then_its_columns_match_the_whole_text() {
    use pearl_tui::char_width;
    for c in ['a', '中', '─', '╭'] {
        assert_eq!(char_width(c), width_of(&c.to_string()), "{c}");
    }
    assert_eq!(char_width('中'), 2);
}

#[rstest]
fn given_items_of_unequal_worth_when_the_row_narrows_then_the_least_worthwhile_yields_first() {
    let items = [
        Worth::new("the logo", 0),
        Worth::new("ctx 40k/128k", 9),
        Worth::new("mem 14M", 4),
    ];
    let (row, whole) = fit_worth(&items, 24, "  ");
    assert!(!whole, "the row claimed to be whole: {row}");
    assert!(row.contains("ctx 40k/128k"), "{row}");
    assert!(row.ends_with('…'), "{row}");
    assert!(width_of(&row) <= 24, "{row}");

    // What survives keeps its own place, so the row reads the same way at
    // every width: the logo is still first, and it is the one that went.
    let (wide, whole) = fit_worth(&items, 40, "  ");
    assert!(whole, "a row that fits dropped something: {wide}");
    assert!(wide.starts_with("the logo"), "{wide}");
    assert!(wide.contains("mem 14M"), "{wide}");
    assert!(!wide.contains('…'), "{wide}");
}

#[rstest]
fn given_two_items_of_one_worth_when_the_row_narrows_then_the_rightmost_yields() {
    let items = [Worth::new("a add", 5), Worth::new("s steer", 5)];
    let (row, whole) = fit_worth(&items, 12, "  ");
    assert!(row.starts_with("a add"), "{row}");
    assert!(!row.contains("steer"), "{row}");
    assert!(row.ends_with('…'), "{row}");
    assert!(!whole, "{row}");
    assert!(width_of(&row) <= 12, "{row}");
}

#[rstest]
fn given_nothing_at_all_when_the_row_is_fitted_then_it_is_empty_and_whole() {
    let (row, whole) = fit_worth(&[], 20, "  ");
    assert_eq!(row, "");
    assert!(whole);
}

#[rstest]
fn given_a_window_that_widens_when_the_row_is_fitted_then_it_never_shows_less() {
    let items = [
        Worth::new("a short name", 56),
        Worth::new("write:~/proj", 60),
        Worth::new("ctx 40k/128k", 90),
    ];
    let mut seen: Vec<String> = Vec::new();
    for width in 10..=60 {
        let (row, _) = fit_worth(&items, width, "  ");
        assert!(width_of(&row) <= width, "{width}: {row}");
        // Every field the narrower window showed is still there.
        if let Some(before) = seen.last() {
            for part in before.split("  ") {
                let part = part.trim_end_matches('…');
                assert!(row.contains(part), "{width} lost {part:?}: {row}");
            }
        }
        seen.push(row);
    }
}
