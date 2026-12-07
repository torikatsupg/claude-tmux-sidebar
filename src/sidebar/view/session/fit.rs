//! Fitting the parts of a row's two places into its width.

use ratatui::style::Style;
use ratatui::text::Span;

use crate::text::{self, ELLIPSIS};

/// One part as drawn. With fewer than `min` cells left for it, it is left out rather than cut. A `whole`
/// part, short and of a fixed width, is never cut: an ellipsis in its place would say nothing.
pub struct Piece {
    pub spans: Vec<Span<'static>>,
    pub min: usize,
    pub whole: bool,
}

impl Piece {
    pub fn new(spans: Vec<Span<'static>>) -> Self {
        Self {
            spans,
            min: 0,
            whole: false,
        }
    }

    pub fn styled(text: impl Into<String>, style: impl Into<Style>) -> Self {
        Self::new(vec![Span::styled(text.into(), style)])
    }

    pub fn at_least(self, min: usize) -> Self {
        Self { min, ..self }
    }

    pub fn whole(self) -> Self {
        Self {
            whole: true,
            ..self
        }
    }

    fn is_empty(&self) -> bool {
        spans_width(&self.spans) == 0
    }
}

/// The left place, then the right one against the end and one free cell. The right place is fitted first,
/// to at most `right_max` cells; the left one gets the rest, one cell away from the right place whenever
/// that has something to show, even when there is no room for it.
pub fn row(
    left: Vec<Piece>,
    right: Vec<Piece>,
    width: usize,
    right_max: usize,
) -> Vec<Span<'static>> {
    let gap = usize::from(right.iter().any(|p| !p.is_empty()));
    let right = place(right, right_max);
    let right_width = spans_width(&right);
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

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Text,
    /// The space between two parts.
    Gap,
    /// A whole part, or a space next to one: kept as it is.
    Kept,
}

struct Item {
    span: Span<'static>,
    kind: Kind,
}

/// The non-empty pieces one space apart, cut to `max` cells with an ellipsis at the end.
fn place(pieces: Vec<Piece>, max: usize) -> Vec<Span<'static>> {
    let joined = pieces.into_iter().filter(|piece| !piece.is_empty()).fold(
        Vec::new(),
        |items: Vec<Item>, piece| {
            let gap = usize::from(!items.is_empty());
            if max.saturating_sub(items_width(&items) + gap) < piece.min {
                return items;
            }
            let after_whole = items.last().is_some_and(|i| i.kind == Kind::Kept);
            let kind = if piece.whole { Kind::Kept } else { Kind::Text };
            let gap = (gap > 0).then(|| Item {
                span: Span::raw(" "),
                kind: if after_whole || piece.whole {
                    Kind::Kept
                } else {
                    Kind::Gap
                },
            });
            let spans = piece.spans.into_iter().map(|span| Item { span, kind });
            items.into_iter().chain(gap).chain(spans).collect()
        },
    );
    cut(joined, max)
}

/// `items` in at most `max` cells. When they need more, the cut text ends in an ellipsis in the style of
/// the text it cuts (of the text before, when the cut falls on a space); kept items stay, and with no
/// room for the cut text at all it goes without an ellipsis.
fn cut(items: Vec<Item>, max: usize) -> Vec<Span<'static>> {
    let kept = items_width(items.iter().filter(|i| i.kind == Kind::Kept));
    let room = max.saturating_sub(kept);
    if items_width(&items) - kept <= room {
        return items.into_iter().map(|i| i.span).collect();
    }
    let mut room = room.checked_sub(1);
    let mut spans = Vec::new();
    let mut style = Style::new();
    for Item { span, kind } in items {
        match room {
            _ if kind == Kind::Kept => spans.push(span),
            Some(left) if span.width() <= left => {
                room = Some(left - span.width());
                if kind == Kind::Text {
                    style = span.style;
                }
                spans.push(span);
            }
            Some(left) => {
                let style = if kind == Kind::Gap { style } else { span.style };
                let content = format!("{}{ELLIPSIS}", text::prefix(&span.content, left));
                spans.push(Span::styled(content, style));
                room = None;
            }
            None => {}
        }
    }
    spans
}

fn items_width<'a>(items: impl IntoIterator<Item = &'a Item>) -> usize {
    items.into_iter().map(|i| i.span.width()).sum()
}

fn spans_width(spans: &[Span<'_>]) -> usize {
    spans.iter().map(Span::width).sum()
}
