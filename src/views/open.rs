//! Centered open-index card.

use std::path::PathBuf;

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Clear, Paragraph};

use crate::app::OpenState;
use crate::views::theme;
use crate::views::{safe_text, truncate_width};

pub fn render(
    frame: &mut Frame,
    area: Rect,
    open: &OpenState,
    recents: &[PathBuf],
    has_loaded_index: bool,
) {
    let width = area.width.saturating_sub(8).clamp(64, 78).min(area.width);
    let recent_lines = if recents.is_empty() {
        1u16
    } else {
        recents.len().min(10) as u16
    };
    let content_height = 9u16 + u16::from(open.error.is_some()) * 2 + recent_lines;
    let height = content_height.min(area.height.saturating_sub(2)).max(10);
    let popup = Rect {
        x: area.x + (area.width.saturating_sub(width)) / 2,
        y: area.y + (area.height.saturating_sub(height)) / 2,
        width,
        height,
    };
    frame.render_widget(Clear, popup);

    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(theme::active_border())
        .title(Line::from(vec![
            Span::styled(" lastref ", theme::accent()),
            Span::styled("open index ", theme::muted()),
        ]));
    let inner = crate::views::pad_x(block.inner(popup));
    frame.render_widget(block, popup);
    let width = inner.width as usize;

    let mut lines = vec![
        Line::from(Span::styled(
            "Open a lastref JSONL index file.",
            Style::new().add_modifier(Modifier::BOLD),
        )),
        Line::raw(""),
        Line::from("Path (or '-' for stdin; empty + Enter loads selected recent):"),
        Line::from(Span::styled(
            truncate_width(&format!("> {}_", open.input), width),
            theme::selected_row(),
        )),
        Line::raw(""),
    ];
    if let Some(error) = &open.error {
        lines.push(Line::from(Span::styled(
            format!("! {}", safe_text(error)),
            theme::error(),
        )));
        lines.push(Line::raw(""));
    }
    lines.push(Line::from(Span::styled(
        "Recent indexes (Tab/Up/Down selects):",
        theme::muted(),
    )));
    if recents.is_empty() {
        lines.push(Line::from(Span::styled("  (none yet)", theme::muted())));
    } else {
        let selected = open
            .recent_cursor
            .unwrap_or(0)
            .min(recents.len().saturating_sub(1));
        for (position, path) in recents.iter().enumerate().take(10) {
            let text = truncate_width(&format!(" › {} {}", position + 1, path.display()), width);
            if position == selected {
                lines.push(Line::from(Span::styled(text, theme::selected_row())));
            } else {
                lines.push(Line::from(text));
            }
        }
    }

    let [body_area, footer_area] =
        Layout::vertical([Constraint::Min(1), Constraint::Length(1)]).areas(inner);
    frame.render_widget(Paragraph::new(lines), body_area);
    let hints = if has_loaded_index {
        &[
            ("Enter", "load"),
            ("Tab/↑↓", "recent"),
            ("Bksp", "edit"),
            ("Esc", "back"),
        ][..]
    } else {
        &[
            ("Enter", "load"),
            ("Tab/↑↓", "recent"),
            ("Bksp", "edit"),
            ("Esc", "quit"),
        ][..]
    };
    frame.render_widget(Paragraph::new(theme::key_hints(hints, width)), footer_area);
}
