//! Stories for reading an answer's markdown without sending syntax to glass.

use pearl_tui::marks::lines;
use pearl_tui::style;
use rstest::rstest;

fn text(rendered: &[ratatui::text::Line<'static>]) -> String {
    rendered
        .iter()
        .map(|line| {
            line.spans
                .iter()
                .map(|span| span.content.as_ref())
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[rstest]
fn given_a_heading_when_drawn_then_the_hashes_are_gone_and_the_words_are_strong() {
    let rendered = lines("## the plan", 40, style::typed());
    let said = text(&rendered);
    assert!(said.contains("the plan"), "{said:?}");
    assert!(!said.contains("##"), "{said:?}");
    assert!(
        rendered[0].spans.iter().any(|span| span
            .style
            .add_modifier
            .contains(ratatui::style::Modifier::BOLD)),
        "the heading is not strong"
    );
}

#[rstest]
fn given_a_list_and_inline_code_when_drawn_then_they_read_as_a_document() {
    let rendered = lines(
        "- one\n- `two`\n\n```rust\nfn x() {}\n```",
        40,
        style::typed(),
    );
    let said = text(&rendered);
    assert!(said.contains("one"), "{said:?}");
    assert!(!said.contains('`'), "backticks reached the glass: {said:?}");
    assert!(said.contains("two"), "{said:?}");
    assert!(said.contains("rust"), "a fence lost its language: {said:?}");
    assert!(said.contains("fn x() {}"), "{said:?}");
}

#[rstest]
fn given_a_long_answer_when_drawn_then_no_row_is_wider_than_the_glass() {
    let width = 24;
    let rendered = lines(
        "This is a long paragraph that has to wrap across several rows without ever crossing the right edge.",
        width,
        style::typed(),
    );
    for line in &rendered {
        let columns: usize = line
            .spans
            .iter()
            .map(|span| pearl_tui::fit::width_of(span.content.as_ref()))
            .sum();
        assert!(columns <= width, "row is {columns} columns wide: {line:?}");
    }
}
