//! Stories for the styles a reading is painted with, and for the key hint that
//! rides at the end of a header item.

use pearl_tui::style::{self, Theme};
use ratatui::style::{Color, Modifier, Style};
use rstest::rstest;

#[rstest]
fn given_a_reading_over_its_band_when_styled_then_it_is_weighted_and_nothing_else() {
    let painted = style::alert();
    assert!(
        painted.add_modifier.contains(Modifier::BOLD),
        "an alert is not weighted"
    );
    assert!(
        !painted.add_modifier.contains(Modifier::UNDERLINED),
        "an alert is not asking a question"
    );
    assert!(
        !painted.add_modifier.contains(Modifier::REVERSED),
        "an alert is not a row a mark chose"
    );
}

#[rstest]
fn given_a_reading_over_its_band_when_painted_then_it_wears_the_runs_own_theme() {
    let expected = match style::theme() {
        Theme::Mono => Style::default().add_modifier(Modifier::BOLD),
        Theme::Color => Style::default()
            .add_modifier(Modifier::BOLD)
            .fg(Color::Indexed(203)),
    };
    assert_eq!(style::alert(), expected);
    // One red in the palette: an alert over a number and a failure share it, so
    // a screen never shows the human two shades of the same state.
    assert_eq!(style::alert().fg, style::failed().fg);
}

#[rstest]
#[case("300s (w|W)", "300s", Some("(w|W)"))]
#[case("fast (\\)", "fast", Some("(\\)"))]
#[case("bal !12.30 USD (m|M)", "bal !12.30 USD", Some("(m|M)"))]
#[case("mem 123M", "mem 123M", None)]
#[case("3 files (2 new)", "3 files (2 new)", None)]
#[case("(w|W)", "(w|W)", None)]
#[case("a (b) then", "a (b) then", None)]
#[case("()", "()", None)]
fn given_a_header_item_when_split_then_the_key_hint_comes_off_the_end(
    #[case] item: &str,
    #[case] reading: &str,
    #[case] hint: Option<&str>,
) {
    assert_eq!(style::split_hint(item), (reading, hint));
}

#[rstest]
fn given_a_long_run_when_the_shimmer_sweeps_then_its_crest_lights_eight_cells() {
    let text = "the queue is draining its last round";
    let spans = style::shimmer_spans(text, style::dim(), 20);
    let lit: usize = spans
        .iter()
        .filter(|span| span.style.add_modifier.contains(Modifier::BOLD))
        .map(|span| span.content.chars().count())
        .sum();
    assert_eq!(
        lit, 8,
        "the crest is not a band eight cells wide: {spans:#?}"
    );
}

#[rstest]
fn given_a_short_run_when_the_shimmer_sweeps_then_the_crest_is_the_whole_run() {
    let spans = style::shimmer_spans("abc", style::dim(), 8);
    let lit: usize = spans
        .iter()
        .filter(|span| span.style.add_modifier.contains(Modifier::BOLD))
        .map(|span| span.content.chars().count())
        .sum();
    assert_eq!(lit, 3, "a short run lost its light: {spans:#?}");
}
