//! Text in tmux's style syntax, such as `#[fg=black,bg=cyan] api `, as styled spans.

use ratatui::style::{Modifier, Style};
use ratatui::text::Span;

use super::theme;
use crate::text;

/// `value` without control or invisible characters, split where a `#[...]` changes the style. The style
/// starts plain; `##` is a `#`, and a `#[` that is not closed stays as text.
pub fn spans(value: &str) -> Vec<Span<'static>> {
    let mut spans = Vec::new();
    let mut style = Style::new();
    let mut run = String::new();
    let value = text::visible(value);
    let mut rest = value.as_str();
    while let Some((before, after)) = rest.split_once('#') {
        run.push_str(before);
        rest = if let Some(after) = after.strip_prefix('#') {
            run.push('#');
            after
        } else if let Some((directive, after)) =
            after.strip_prefix('[').and_then(|a| a.split_once(']'))
        {
            push(&mut spans, std::mem::take(&mut run), style);
            style = apply(style, directive);
            after
        } else {
            run.push('#');
            after
        };
    }
    run.push_str(rest);
    push(&mut spans, run, style);
    spans
}

fn push(spans: &mut Vec<Span<'static>>, run: String, style: Style) {
    if !run.is_empty() {
        spans.push(Span::styled(run, style));
    }
}

/// The words of a `#[...]`, separated by commas or spaces; a word it does not know is skipped.
fn apply(style: Style, directive: &str) -> Style {
    directive
        .split([',', ' '])
        .map(str::to_ascii_lowercase)
        .fold(style, |style, word| word_style(style, &word))
}

/// A color is read as `@cts_color_*` reads it, but `default` is the row's own, so the row's background
/// shows through.
fn word_style(style: Style, word: &str) -> Style {
    match word.split_once('=') {
        Some(("fg", "default")) => Style { fg: None, ..style },
        Some(("bg", "default")) => Style { bg: None, ..style },
        Some(("fg", value)) => theme::color(value).map_or(style, |c| style.fg(c)),
        Some(("bg", value)) => theme::color(value).map_or(style, |c| style.bg(c)),
        Some(_) => style,
        None => attributes(style, word),
    }
}

fn attributes(style: Style, word: &str) -> Style {
    match word {
        "default" => Style::new(),
        "none" => style.remove_modifier(Modifier::all()),
        _ => match word.strip_prefix("no").and_then(attribute) {
            Some(modifier) => style.remove_modifier(modifier),
            None => attribute(word).map_or(style, |m| style.add_modifier(m)),
        },
    }
}

fn attribute(word: &str) -> Option<Modifier> {
    let modifier = match word {
        "bold" => Modifier::BOLD,
        "dim" => Modifier::DIM,
        "italics" => Modifier::ITALIC,
        "underscore" => Modifier::UNDERLINED,
        "reverse" => Modifier::REVERSED,
        "strikethrough" => Modifier::CROSSED_OUT,
        "blink" => Modifier::SLOW_BLINK,
        "hidden" => Modifier::HIDDEN,
        _ => return None,
    };
    Some(modifier)
}
