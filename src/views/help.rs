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
        Line::raw("1 why  2 timeline  3 suggest  Tab/BackTab views  ? help  o open  r reload"),
        Line::raw("Timeline: arrows/hjkl move  PgUp/PgDn  Space toggle  a all  c clear  i invert"),
        Line::raw("d delete commands   q / Ctrl-C quit"),
        Line::raw("Suggestions: type target (B,K/KiB,M/MiB,G/GiB,T/TiB)  Enter run  y apply"),
        Line::raw("t max if unreachable  Esc timeline  Tab view"),
        Line::raw("Open: Enter load  Tab recent  Backspace edit  Esc cancel"),
        Line::raw("Command modal: Esc/d close  j/k scroll  PgUp/PgDn"),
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
