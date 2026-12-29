//! Ratatui rendering for the T0 screens.

use std::path::PathBuf;

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Clear, Paragraph, Wrap};

use crate::app::{AppState, LoadedState, OpenState};

/// Minimum terminal width; below this a "too small" message is shown.
pub const MIN_WIDTH: u16 = 60;
/// Minimum terminal height; below this a "too small" message is shown.
pub const MIN_HEIGHT: u16 = 16;

/// Render the entire application frame.
pub fn render(frame: &mut Frame, state: &AppState) {
    let area = frame.area();
    if area.width < MIN_WIDTH || area.height < MIN_HEIGHT {
        render_too_small(frame, area);
        return;
    }

    if let Some(open) = state.open.as_ref() {
        render_open(frame, area, open, &state.recents);
    } else if let Some(loaded) = state.loaded.as_ref() {
        render_loaded(frame, area, loaded);
    } else {
        render_message(frame, area, "No index loaded. Press q to quit.");
    }

    if state.help_open {
        render_help_overlay(frame, area);
    }
}

fn accent_style() -> Style {
    Style::new().add_modifier(Modifier::REVERSED | Modifier::BOLD)
}

fn render_too_small(frame: &mut Frame, area: Rect) {
    let message = format!(
        "terminal too small (need {}x{}, have {}x{})",
        MIN_WIDTH, MIN_HEIGHT, area.width, area.height
    );
    render_message(frame, area, &message);
}

fn render_message(frame: &mut Frame, area: Rect, message: &str) {
    let paragraph = Paragraph::new(message)
        .wrap(Wrap { trim: true })
        .block(Block::bordered());
    frame.render_widget(paragraph, area);
}

fn render_loaded(frame: &mut Frame, area: Rect, loaded: &LoadedState) {
    let [header, body, footer] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(3),
        Constraint::Length(1),
    ])
    .areas(area);

    render_header(frame, header, &loaded.index);
    render_loaded_body(frame, body, loaded);
    render_footer(frame, footer, " o open   r reload   ? help   q quit ");
}

fn render_header(frame: &mut Frame, area: Rect, index: &lastref_core::Index) {
    let filesystem = &index.filesystem;
    let scanned_date = index.scanned_at.get(..10).unwrap_or(&index.scanned_at);
    let mut spans = vec![
        Span::styled(" lastref ", accent_style()),
        Span::raw(format!(
            " {}   uuid {}   scanned {}",
            filesystem.mountpoint,
            short_uuid(&filesystem.uuid),
            scanned_date
        )),
    ];
    if filesystem.stale {
        spans.push(Span::styled("  [STALE]", accent_style()));
    }
    frame.render_widget(Paragraph::new(Line::from(spans)), area);
}

fn short_uuid(uuid: &str) -> String {
    if uuid.chars().count() <= 12 {
        return uuid.to_string();
    }
    let start: String = uuid.chars().take(8).collect();
    let end: String = uuid
        .chars()
        .rev()
        .take(4)
        .collect::<String>()
        .chars()
        .rev()
        .collect();
    format!("{start}…{end}")
}

fn render_loaded_body(frame: &mut Frame, area: Rect, loaded: &LoadedState) {
    let index = &loaded.index;
    let filesystem = &index.filesystem;
    let mut lines = vec![
        Line::from(format!("Source: {}", loaded.source.describe())),
        Line::from(format!(
            "Filesystem: {}   UUID {}   scanned {}   generations {}..{}",
            filesystem.mountpoint,
            filesystem.uuid,
            index.scanned_at,
            filesystem.generation_start,
            filesystem.generation_end,
        )),
        Line::from(format!(
            "Snapshots: {}   Live roots: {}   Data groups: {}   Metadata groups: {}   Files: {}",
            index.snapshots.len(),
            index.live_roots.len(),
            index.groups.len(),
            index.metadata_groups.len(),
            index.files.len(),
        )),
        Line::raw(""),
    ];

    if let Some(notice) = &loaded.notice {
        let style = if notice.is_error {
            Style::new().add_modifier(Modifier::BOLD)
        } else {
            Style::new()
        };
        lines.push(Line::from(Span::styled(
            format!(
                "{} {}",
                if notice.is_error { "!" } else { "i" },
                notice.message
            ),
            style,
        )));
        lines.push(Line::raw(""));
    }

    lines.push(Line::raw(
        "Index loaded. Opening view, timeline, suggestions, and detail views arrive in later milestones.",
    ));

    let block = Block::bordered().title(" Index ");
    let inner = block.inner(area);
    frame.render_widget(block, area);
    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), inner);
}

fn render_open(frame: &mut Frame, area: Rect, open: &OpenState, recents: &[PathBuf]) {
    let [header, body, footer] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(3),
        Constraint::Length(1),
    ])
    .areas(area);

    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(" lastref-tui ", accent_style()),
            Span::raw(" open an index "),
        ])),
        header,
    );

    let mut lines = vec![
        Line::raw("Index path (use '-' for stdin):"),
        Line::from(format!("> {}_", open.input)),
        Line::raw(""),
    ];
    if let Some(error) = &open.error {
        lines.push(Line::from(Span::styled(
            format!("! {error}"),
            Style::new().add_modifier(Modifier::BOLD),
        )));
        lines.push(Line::raw(""));
    }
    lines.push(Line::raw("Recent indexes (Tab to cycle):"));
    if recents.is_empty() {
        lines.push(Line::raw("  (none yet)"));
    } else {
        for (position, path) in recents.iter().enumerate() {
            lines.push(Line::from(format!(
                "  {}. {}",
                position + 1,
                path.display()
            )));
        }
    }

    let block = Block::bordered().title(" Open index ");
    let inner = block.inner(body);
    frame.render_widget(block, body);
    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), inner);

    render_footer(
        frame,
        footer,
        " Enter load   Tab recent   Backspace edit   Esc cancel ",
    );
}

fn render_footer(frame: &mut Frame, area: Rect, keys: &str) {
    frame.render_widget(Paragraph::new(Line::from(keys)), area);
}

fn render_help_overlay(frame: &mut Frame, area: Rect) {
    let popup = centered_rect(70, 22, area);
    frame.render_widget(Clear, popup);

    let lines = vec![
        Line::raw("Read-only: never scans, deletes, or runs commands."),
        Line::raw("Global"),
        Line::raw("  q / Ctrl-C   Quit"),
        Line::raw("  ?            Toggle this help"),
        Line::raw("  Esc          Close help or prompt"),
        Line::raw("  o            Open another index"),
        Line::raw("  r            Reload current index (path loads only)"),
        Line::raw("Open prompt"),
        Line::raw("  Enter        Load path (or '-' for stdin)"),
        Line::raw("  Tab          Cycle recent index paths"),
        Line::raw("  Backspace    Edit path"),
        Line::raw("  Esc          Cancel prompt"),
        Line::raw(""),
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

fn centered_rect(width: u16, height: u16, area: Rect) -> Rect {
    let width = width.min(area.width);
    let height = height.min(area.height);
    Rect {
        x: area.x + (area.width - width) / 2,
        y: area.y + (area.height - height) / 2,
        width,
        height,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::AppState;
    use crate::source::IndexSource;
    use lastref_core::Index;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use ratatui::layout::Position;

    const V2_FIXTURE: &str = include_str!("../tests/fixtures/snapper-v2.jsonl");

    fn fixture() -> Index {
        lastref_core::read_index_str(V2_FIXTURE).unwrap()
    }

    fn screen(state: &AppState, width: u16, height: u16) -> String {
        let backend = TestBackend::new(width, height);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal.draw(|frame| render(frame, state)).unwrap();
        let buffer = terminal.backend().buffer();
        let area = *buffer.area();
        let mut text = String::new();
        for y in 0..area.height {
            for x in 0..area.width {
                if let Some(cell) = buffer.cell(Position::new(area.x + x, area.y + y)) {
                    text.push_str(cell.symbol());
                }
            }
            text.push('\n');
        }
        text
    }

    fn loaded_state() -> AppState {
        AppState::loaded(
            IndexSource::Path(PathBuf::from("/tmp/index.jsonl")),
            fixture(),
            Vec::new(),
            None,
        )
    }

    #[test]
    fn loaded_screen_shows_header_metadata_and_keys() {
        let state = loaded_state();
        let text = screen(&state, 80, 24);
        assert!(text.contains("lastref"));
        assert!(text.contains("/"));
        assert!(text.contains("11111111-2222-3333-4444-555555555555"));
        assert!(text.contains("2026-12-29T12:00:00Z"));
        assert!(text.contains("Snapshots: 2"));
        assert!(text.contains("o open"));
        assert!(text.contains("r reload"));
        assert!(text.contains("? help"));
        assert!(text.contains("q quit"));
    }

    #[test]
    fn fresh_index_has_no_stale_badge() {
        let text = screen(&loaded_state(), 80, 24);
        assert!(!text.contains("[STALE]"));
    }

    #[test]
    fn stale_index_shows_stale_badge() {
        let mut index = fixture();
        index.filesystem.stale = true;
        let state = AppState::loaded(
            IndexSource::Path(PathBuf::from("/tmp/index.jsonl")),
            index,
            Vec::new(),
            None,
        );
        let text = screen(&state, 80, 24);
        assert!(text.contains("[STALE]"));
    }

    #[test]
    fn open_screen_shows_prompt_recents_and_keys() {
        let state = AppState::open_prompt(
            vec![
                PathBuf::from("/tmp/one.jsonl"),
                PathBuf::from("/tmp/two.jsonl"),
            ],
            None,
        );
        let text = screen(&state, 80, 24);
        assert!(text.contains("Index path"));
        assert!(text.contains("/tmp/one.jsonl"));
        assert!(text.contains("/tmp/two.jsonl"));
        assert!(text.contains("Enter load"));
        assert!(text.contains("Tab recent"));
        assert!(text.contains("Esc cancel"));
    }

    #[test]
    fn open_screen_without_recents_shows_empty_state() {
        let state = AppState::open_prompt(Vec::new(), None);
        let text = screen(&state, 80, 24);
        assert!(text.contains("(none yet)"));
    }

    #[test]
    fn open_screen_shows_inline_error() {
        let mut state = AppState::open_prompt(Vec::new(), None);
        state.open.as_mut().unwrap().error = Some("cannot read /nope: I/O error".to_string());
        let text = screen(&state, 80, 24);
        assert!(text.contains("cannot read /nope"));
    }

    #[test]
    fn loaded_screen_shows_reload_error_notice() {
        let mut state = loaded_state();
        state.apply_load_error("malformed index at line 1".to_string());
        let text = screen(&state, 80, 24);
        assert!(text.contains("reload failed: malformed index at line 1"));
    }

    #[test]
    fn help_overlay_shows_read_only_contract_and_keys() {
        let mut state = loaded_state();
        state.help_open = true;
        let text = screen(&state, 80, 24);
        assert!(text.contains("Help"));
        assert!(text.contains("Read-only"));
        assert!(text.contains("Toggle this help"));
        assert!(text.contains("Reload current index"));
    }

    #[test]
    fn tiny_terminal_shows_too_small_message() {
        let state = loaded_state();
        let text = screen(&state, 40, 10);
        assert!(text.contains("terminal too small"));
        assert!(text.contains("40x10"));
        assert!(!text.contains("uuid"));
    }

    #[test]
    fn help_overlay_fits_minimum_terminal_size() {
        let mut state = loaded_state();
        state.help_open = true;
        let text = screen(&state, MIN_WIDTH, MIN_HEIGHT);
        assert!(text.contains("Help"));
        assert!(text.contains("Read-only"));
        assert!(text.contains("close help"));
    }

    #[test]
    fn loaded_screen_fits_120x40() {
        let state = loaded_state();
        let text = screen(&state, 120, 40);
        assert!(text.contains("Index loaded"));
    }
}
