//! Help overlay.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Clear, Paragraph, Wrap};

use crate::views::centered_rect;

pub fn render(frame: &mut Frame, area: Rect) {
    let popup = centered_rect(72, 22, area);
    frame.render_widget(Clear, popup);

    let lines = vec![
        Line::from(Span::styled(
            "Read-only: never scans, deletes, or runs commands.",
            Style::new().add_modifier(Modifier::BOLD),
        )),
        Line::raw("Views: 1 why  2 timeline  3 suggestions  4 detail  Tab cycle"),
        Line::raw("  o open  r reload  ? help  q / Ctrl-C quit"),
        Line::raw("Timeline: arrows/hjkl move  PgUp/PgDn  Home/End  Space toggle"),
        Line::raw("  a all  c clear  i invert  d delete commands  q quit"),
        Line::raw("Suggestions: target B/K/M/G/T (binary)  Enter run  y apply"),
        Line::raw("  t max when unreachable  Esc timeline  Tab views"),
        Line::raw("Detail: jk move  Enter folder  Bksp/Left up  [/] root  s sort"),
        Line::raw("  / or f filter (Enter keep, Esc clear)  d delete commands"),
        Line::raw("Open: Enter load (empty = recent)  Tab/Up/Down recent  Bksp edit"),
        Line::raw("Text entry captures digits/q; Tab cycles views after Enter/Esc."),
        Line::raw("Modal: Esc/d close  j/k scroll  PgUp/PgDn (read-only)"),
        Line::raw("Press Esc or ? to close help."),
    ];

    let block = Block::bordered().title(" Help ");
    frame.render_widget(
        Paragraph::new(lines)
            .wrap(Wrap { trim: false })
            .block(block),
        popup,
    );
}
