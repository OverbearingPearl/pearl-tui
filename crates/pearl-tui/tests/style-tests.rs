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

/// How many cells of `text` the shimmer lights at `phase`.
fn lit(text: &str, phase: u64) -> usize {
    style::shimmer_spans(text, style::dim(), phase)
        .iter()
        .filter(|span| span.style.add_modifier.contains(Modifier::BOLD))
        .map(|span| span.content.chars().count())
        .sum()
}

#[rstest]
#[case("abcdefghij", 3, "a ten-cell run is swept by a three-cell crest")]
#[case("abcdefghijk", 3, "an eleven-cell run is swept by a three-cell crest")]
#[case(
    "abcdefghijklmnopqrstu",
    7,
    "a twenty-one-cell run scales to a seven-cell crest"
)]
#[case(
    "abcdefghijklmnopqrstuvwx",
    8,
    "a twenty-four-cell run fills the crest to eight"
)]
#[case(
    "abcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrst",
    8,
    "a long run's crest stops at eight cells"
)]
#[case("abcde", 3, "a five-cell run is swept by the narrowest crest")]
#[case("abc", 3, "a three-cell run lights whole")]
fn given_a_run_when_the_shimmer_sweeps_then_the_crest_scales_and_stays_three_to_eight(
    #[case] text: &str,
    #[case] widest: usize,
    #[case] why: &str,
) {
    let len = text.chars().count() as u64;
    let mut seen_max = 0usize;
    for phase in 1..=(len + 8 + 4) * 2 {
        let lit = lit(text, phase);
        assert!(
            lit <= widest,
            "{why}: {lit} lit at phase {phase}, wider than {widest}: {:#?}",
            style::shimmer_spans(text, style::dim(), phase)
        );
        seen_max = seen_max.max(lit);
    }
    assert_eq!(seen_max, widest, "{why}: the crest never reached its width");
}

#[rstest]
fn given_a_rule_when_it_is_painted_then_it_wears_the_terminals_own_dim_ink() {
    // No grey slot of our own: a rule that picked one was darker than the
    // words it carries on a palette we never saw.
    assert_eq!(
        style::border(),
        Style::default().add_modifier(Modifier::DIM)
    );
    assert_eq!(style::border().fg, None);
}

#[rstest]
fn given_the_wordmarks_heart_when_it_is_painted_then_it_is_pink_and_weighted() {
    let expected = match style::theme() {
        Theme::Mono => Style::default().add_modifier(Modifier::BOLD),
        Theme::Color => Style::default()
            .add_modifier(Modifier::BOLD)
            .fg(Color::Indexed(205)),
    };
    assert_eq!(style::heart(), expected);
    // The resting half of a beat keeps the same pink and gives up the weight,
    // so a monochrome terminal still sees the heart go quiet.
    assert_eq!(style::heart_rest().fg, style::heart().fg);
    assert!(style::heart_rest().add_modifier.contains(Modifier::DIM));
    // The heart is not a state: the pink is not the one red this palette
    // spends on a warning, so a heart can never be read as an alert.
    if style::theme() == Theme::Color {
        assert_ne!(style::heart().fg, style::alert().fg);
        assert_ne!(style::heart().fg, style::failed().fg);
    }
}
