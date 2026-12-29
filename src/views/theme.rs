//! Shared visual theme and Impala-inspired styling helpers.

use std::sync::OnceLock;

use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType};

use crate::views::display_width;

/// Honor NO_COLOR (non-empty value disables color styling).
pub(crate) fn colors_enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var_os("NO_COLOR").is_none_or(|value| value.is_empty()))
}

pub(crate) fn accent() -> Style {
    if colors_enabled() {
        Style::new().fg(Color::Cyan).add_modifier(Modifier::BOLD)
    } else {
        Style::new().add_modifier(Modifier::REVERSED | Modifier::BOLD)
    }
}

pub(crate) fn success() -> Style {
    if colors_enabled() {
        Style::new()
            .fg(Color::LightGreen)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::new().add_modifier(Modifier::BOLD)
    }
}

pub(crate) fn warn() -> Style {
    if colors_enabled() {
        Style::new()
            .fg(Color::LightYellow)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::new().add_modifier(Modifier::BOLD)
    }
}

pub(crate) fn error() -> Style {
    if colors_enabled() {
        Style::new()
            .fg(Color::LightRed)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::new().add_modifier(Modifier::REVERSED | Modifier::BOLD)
    }
}

pub(crate) fn muted() -> Style {
    if colors_enabled() {
        Style::new().fg(Color::Gray)
    } else {
        Style::new().add_modifier(Modifier::DIM)
    }
}

pub(crate) fn selected_row() -> Style {
    if colors_enabled() {
        Style::new()
            .fg(Color::Black)
            .bg(Color::Cyan)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::new().add_modifier(Modifier::REVERSED | Modifier::BOLD)
    }
}

pub(crate) fn key_style() -> Style {
    if colors_enabled() {
        Style::new()
            .fg(Color::Black)
            .bg(Color::Cyan)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::new().add_modifier(Modifier::REVERSED | Modifier::BOLD)
    }
}

pub(crate) fn active_border() -> Style {
    if colors_enabled() {
        Style::new().fg(Color::Cyan)
    } else {
        Style::new().add_modifier(Modifier::BOLD)
    }
}

pub(crate) fn inactive_border() -> Style {
    if colors_enabled() {
        Style::new().fg(Color::DarkGray)
    } else {
        Style::new()
    }
}

pub(crate) fn panel(title: Line<'static>, active: bool) -> Block<'static> {
    Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(if active {
            active_border()
        } else {
            inactive_border()
        })
        .title(title)
}

pub(crate) fn panel_title(text: &str, active: bool) -> Line<'static> {
    let style = if active { accent() } else { muted() };
    Line::from(Span::styled(format!(" {text} "), style))
}

/// Build a compact footer of key chips, dropping trailing hints that do not
/// fit the available width.
pub(crate) fn key_hints(hints: &[(&str, &str)], max_width: usize) -> Line<'static> {
    let mut spans: Vec<Span<'static>> = Vec::new();
    let mut used = 0usize;
    for (key, label) in hints {
        let key_text = format!(" {key} ");
        let label_text = format!("{label}  ");
        let piece = display_width(&key_text) + display_width(&label_text);
        if used + piece > max_width && !spans.is_empty() {
            break;
        }
        spans.push(Span::styled(key_text, key_style()));
        spans.push(Span::raw(label_text));
        used += piece;
    }
    Line::from(spans)
}
