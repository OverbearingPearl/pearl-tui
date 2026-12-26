//! Stories for fitting text to the glass without counting cells wrong.

use pearl_tui::fit::{fit, fit_keeping, head, label_keeping, middle, tail, tail_path, width_of};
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
