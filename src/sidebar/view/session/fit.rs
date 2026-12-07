//! Fitting the parts of a row's two places into its width.

use ratatui::style::Style;
use ratatui::text::Span;

use crate::text::{self, ELLIPSIS};

/// One part as drawn, and the fewest cells it is shown in: with less room it is left out, not cut.
pub struct Piece {
    pub spans: Vec<Span<'static>>,
    pub min: usize,
}

impl Piece {
    pub fn new(spans: Vec<Span<'static>>) -> Self {
        Self { spans, min: 0 }
    }

    pub fn styled(text: impl Into<String>, style: impl Into<Style>) -> Self {
        Self::new(vec![Span::styled(text.into(), style)])
    }

    pub fn at_least(self, min: usize) -> Self {
        Self { min, ..self }
    }
}

/// The left place, then the right one against the end and one free cell. The right place is fitted first,
/// to at most `right_max` cells; the left one gets the rest, one cell away from it.
pub fn row(
    left: Vec<Piece>,
    right: Vec<Piece>,
    width: usize,
    right_max: usize,
) -> Vec<Span<'static>> {
    let right = place(right, right_max);
    let right_width = spans_width(&right);
    let gap = usize::from(right_width > 0);
    let left = place(left, width.saturating_sub(1 + gap + right_width));
    let pad = width.saturating_sub(1 + right_width + spans_width(&left));
    [
        left,
        vec![Span::raw(" ".repeat(pad))],
        right,
        vec![Span::raw(" ")],
    ]
    .concat()
}

/// The non-empty pieces one space apart, cut to `max` cells with an ellipsis at the end.
fn place(pieces: Vec<Piece>, max: usize) -> Vec<Span<'static>> {
    let joined = pieces
        .into_iter()
        .filter(|piece| spans_width(&piece.spans) > 0)
        .fold(Vec::new(), |spans, piece| {
            let gap = usize::from(!spans.is_empty());
            if max.saturating_sub(spans_width(&spans) + gap) < piece.min {
                return spans;
            }
            let gap = (gap > 0).then(|| Span::raw(" "));
            spans.into_iter().chain(gap).chain(piece.spans).collect()
        });
    cut(joined, max)
}

/// `spans` in at most `max` cells; when they need more, the cell before the cut is an ellipsis in the
/// style of the span it cuts.
fn cut(spans: Vec<Span<'static>>, max: usize) -> Vec<Span<'static>> {
    if spans_width(&spans) <= max {
        return spans;
    }
    let Some(room) = max.checked_sub(1) else {
        return Vec::new();
    };
    let mut kept = Vec::new();
    let mut used = 0;
    for span in spans {
        let width = span.width();
        if used + width > room {
            let content = format!(
                "{}{ELLIPSIS}",
                text::prefix(&span.content, room.saturating_sub(used))
            );
            kept.push(Span::styled(content, span.style));
            break;
        }
        used += width;
        kept.push(span);
    }
    kept
}

fn spans_width(spans: &[Span<'_>]) -> usize {
    spans.iter().map(Span::width).sum()
}
