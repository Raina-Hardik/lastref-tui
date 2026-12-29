//! Help overlay.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Clear, Paragraph};

use crate::views::{centered_rect, theme};

pub fn render(frame: &mut Frame, area: Rect) {
    let width = area.width.saturating_sub(8).clamp(68, 82).min(area.width);
    let height = area.height.saturating_sub(2).clamp(1, 22);
    let popup = centered_rect(width, height, area);
    frame.render_widget(Clear, popup);

    let heading = |text: &str| Line::from(Span::styled(text.to_string(), theme::accent()));
    let bold = Style::new().add_modifier(Modifier::BOLD);
    let lines = vec![
        Line::from(Span::styled(
            "Read-only: never scans, deletes, or runs commands.",
            bold,
        )),
        Line::raw(""),
        heading("Views"),
        Line::raw("  1 Why  2 Timeline  3 Suggest  4 Detail    Tab/BackTab cycle"),
        Line::raw("  o open   r reload   ? help   q / Ctrl+C quit"),
        Line::raw(""),
        heading("Timeline"),
        Line::raw("  arrows/hjkl move  PgUp/PgDn  Home/End  Space/Enter toggle"),
        Line::raw("  a all   c clear   i invert   d delete commands"),
        Line::raw(""),
        heading("Suggestions"),
        Line::raw("  target: B, K/KiB, M/MiB, G/GiB, T/TiB (results update live)"),
        Line::raw("  Enter validate   y apply   t max if unreachable   Esc timeline"),
        Line::raw(""),
        Line::raw("  Detail: jk move  Enter folder  Bksp/Left up  [/] root  s sort"),
        Line::raw("  Why: arrows select  Enter open/read  Bksp/Esc back"),
        heading("Open index"),
        Line::raw("  Enter load (empty=recent)  Tab/Up/Down recent  Bksp  Esc quit"),
        Line::raw("  Modal: Esc/d close  j/k scroll  PgUp/PgDn  ·  Esc/? close help"),
    ];

    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(theme::active_border())
        .title(Line::from(vec![
            Span::styled(" Help ", theme::accent()),
            Span::styled("· ? or Esc closes ", theme::muted()),
        ]));
    let inner = crate::views::pad_x(block.inner(popup));
    frame.render_widget(block, popup);
    frame.render_widget(Paragraph::new(lines), inner);
}
