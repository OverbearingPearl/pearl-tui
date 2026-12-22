//! A reusable scrollable chooser: title, windowed rows, checked mark,
//! selected-row highlight, range indicator and optional footer.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::text::Line;
use ratatui::widgets::Paragraph;

use crate::style;

/// One list screen. `checked` marks the value in force; `selected` is the
/// highlighted row and is always kept in the visible window.
pub struct Chooser<'a> {
    pub title: &'a str,
    pub rows: &'a [String],
    pub selected: usize,
    pub checked: Option<usize>,
    pub hint: &'a str,
    pub footer: Option<&'a str>,
    pub numbered: bool,
}

impl Chooser<'_> {
    /// The visible slice `(start, end)` that keeps `selected` on screen.
    pub fn window(total: usize, selected: usize, height: usize) -> (usize, usize) {
        let visible = height.max(1);
        if total <= visible {
            return (0, total);
        }
        let start = (selected + 1).saturating_sub(visible).min(total - visible);
        (start, (start + visible).min(total))
    }

    pub fn render(&self, frame: &mut Frame, area: Rect) {
        let footer_rows = usize::from(self.footer.is_some());
        let room = (area.height as usize)
            .saturating_sub(1 + footer_rows)
            .max(1);
        let (start, end) = Self::window(self.rows.len(), self.selected, room);
        let heading = if end < self.rows.len() || start > 0 {
            format!(
                "{}  [{}-{}/{}]  {}",
                self.title,
                start + 1,
                end,
                self.rows.len(),
                self.hint
            )
        } else if self.hint.is_empty() {
            self.title.to_string()
        } else {
            format!("{}  {}", self.title, self.hint)
        };
        let mut lines = vec![Line::styled(heading, style::strong())];
        let count = self.rows.len().to_string().len();
        for (i, row) in self.rows.iter().enumerate().take(end).skip(start) {
            let mark = if self.checked == Some(i) { "*" } else { " " };
            let text = if self.numbered {
                format!("{mark} {:>count$}  {row}", i + 1)
            } else {
                format!("{mark} {row}")
            };
            let line = if i == self.selected {
                Line::styled(text, style::marked())
            } else {
                Line::raw(text)
            };
            lines.push(line);
        }
        if let Some(footer) = self.footer {
            lines.push(Line::styled(footer.to_string(), style::notice()));
        }
        frame.render_widget(Paragraph::new(lines), area);
    }
}

/// Convenience: the visible window for a list of `total` rows at `height`.
pub fn window(total: usize, selected: usize, height: usize) -> (usize, usize) {
    Chooser::window(total, selected, height)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_keeps_selection_visible_and_ranges_align() {
        assert_eq!(window(13, 12, 5), (8, 13));
        assert_eq!(window(13, 0, 5), (0, 5));
        assert_eq!(window(3, 2, 5), (0, 3));
    }
}
