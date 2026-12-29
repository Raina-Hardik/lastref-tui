//! Ratatui rendering for the TUI screens.

mod command;
mod detail;
mod help;
mod opening;
mod suggestions;
mod timeline;

use std::path::PathBuf;

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph, Wrap};

use crate::app::{AppState, LoadedState, Notice, OpenState, View};
use crate::format::format_bytes;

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
        help::render(frame, area);
    }
}

pub(crate) fn accent_style() -> Style {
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
    if let Some(notice) = &loaded.notice {
        let [header, notice_area, body, status, footer] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Min(3),
            Constraint::Length(1),
            Constraint::Length(1),
        ])
        .areas(area);
        render_header(frame, header, &loaded.index);
        render_notice(frame, notice_area, notice);
        render_view_body(frame, body, loaded);
        render_status(frame, status, loaded);
        render_footer(frame, footer, footer_keys(loaded.view));
    } else {
        let [header, body, status, footer] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Min(3),
            Constraint::Length(1),
            Constraint::Length(1),
        ])
        .areas(area);
        render_header(frame, header, &loaded.index);
        render_view_body(frame, body, loaded);
        render_status(frame, status, loaded);
        render_footer(frame, footer, footer_keys(loaded.view));
    }

    if loaded.command_modal.is_some() {
        command::render(frame, area, loaded);
    }
}

fn render_view_body(frame: &mut Frame, area: Rect, loaded: &LoadedState) {
    match loaded.view {
        View::Opening => opening::render(frame, area, loaded),
        View::Timeline => timeline::render(frame, area, loaded),
        View::Suggestions => suggestions::render(frame, area, loaded),
        View::Detail => detail::render(frame, area, loaded),
    }
}

fn render_header(frame: &mut Frame, area: Rect, index: &lastref_core::Index) {
    let filesystem = &index.filesystem;
    let stale_suffix = if filesystem.stale { "  [STALE]" } else { "" };
    let full_rest = format!(
        " {}  {}  {}{}",
        filesystem.mountpoint, filesystem.uuid, index.scanned_at, stale_suffix
    );
    let full_width = " lastref ".len() + full_rest.chars().count();

    let spans = if full_width <= area.width as usize {
        let mut spans = vec![
            Span::styled(" lastref ", accent_style()),
            Span::raw(format!(
                " {}  {}  {}",
                filesystem.mountpoint, filesystem.uuid, index.scanned_at
            )),
        ];
        if filesystem.stale {
            spans.push(Span::styled("  [STALE]", accent_style()));
        }
        spans
    } else {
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
        spans
    };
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

fn render_notice(frame: &mut Frame, area: Rect, notice: &Notice) {
    let style = if notice.is_error {
        Style::new().add_modifier(Modifier::BOLD)
    } else {
        Style::new()
    };
    let prefix = if notice.is_error { "!" } else { "i" };
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            format!("{prefix} {}", notice.message),
            style,
        ))),
        area,
    );
}

fn render_status(frame: &mut Frame, area: Rect, loaded: &LoadedState) {
    let index = &loaded.index;
    let selection = &loaded.timeline.selection;
    let freed = loaded.freed_bytes();
    let freed_metadata = loaded.freed_metadata_bytes();
    let total_items = loaded.timeline.items.len();
    let fully_selected = loaded
        .timeline
        .items
        .iter()
        .filter(|item| item.is_fully_selected(selection))
        .count();
    let partial = loaded
        .timeline
        .items
        .iter()
        .filter(|item| item.is_partially_selected(selection))
        .count();
    let remaining = index.totals.data_used_bytes.saturating_sub(freed);
    let mut text = format!("Selected {fully_selected}/{total_items}");
    if partial > 0 {
        text.push_str(&format!(" (+{partial}p)"));
    }
    text.push_str(&format!(
        " · freed {} data + {} meta · data {} → {}",
        format_bytes(freed),
        format_bytes(freed_metadata),
        format_bytes(index.totals.data_used_bytes),
        format_bytes(remaining),
    ));
    frame.render_widget(Paragraph::new(Line::from(text)), area);
}

fn footer_keys(view: View) -> &'static str {
    match view {
        View::Opening => {
            "1 why 2 timeline 3 suggest 4 detail  d cmds  o open  r reload  ? help  q quit"
        }
        View::Timeline => {
            "jk move  Space toggle  a all  c clear  i invert  d cmds  1-4  ? help  q quit"
        }
        View::Suggestions => "Enter run  y apply  Esc timeline  Tab views  Ctrl-C quit",
        View::Detail => {
            "jk move Enter open Bksp up [/] root / filter s sort d cmds 1-4 ? help q quit"
        }
    }
}

fn render_footer(frame: &mut Frame, area: Rect, keys: &str) {
    frame.render_widget(Paragraph::new(Line::from(keys)), area);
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

pub(crate) fn truncate_chars(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_string();
    }
    if max_chars == 0 {
        return String::new();
    }
    let mut out: String = text.chars().take(max_chars - 1).collect();
    out.push('…');
    out
}

#[cfg(test)]
pub(crate) fn render_screen(state: &AppState, width: u16, height: u16) -> String {
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use ratatui::layout::Position;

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::AppState;
    use crate::source::IndexSource;
    use std::path::PathBuf;

    const V2_FIXTURE: &str = include_str!("../../tests/fixtures/snapper-v2.jsonl");

    fn fixture() -> lastref_core::Index {
        lastref_core::read_index_str(V2_FIXTURE).unwrap()
    }

    fn loaded_state() -> AppState {
        AppState::loaded(
            IndexSource::Path(PathBuf::from("/tmp/index.jsonl")),
            fixture(),
            Vec::new(),
            None,
        )
    }

    fn screen(state: &AppState, width: u16, height: u16) -> String {
        render_screen(state, width, height)
    }

    #[test]
    fn loaded_screen_shows_header_metadata_and_keys() {
        let state = loaded_state();
        let text = screen(&state, 80, 24);
        assert!(text.contains("lastref"));
        assert!(text.contains("/"));
        assert!(text.contains("11111111-2222-3333-4444-555555555555"));
        assert!(text.contains("2026-12-29T12:00:00Z"));
        assert!(text.contains("Why is this disk full?"));
        assert!(text.contains("q quit"));
    }

    #[test]
    fn header_uses_full_metadata_when_it_fits_and_compact_when_narrow() {
        let wide = screen(&loaded_state(), 80, 24);
        assert!(wide.contains("11111111-2222-3333-4444-555555555555"));
        assert!(wide.contains("2026-12-29T12:00:00Z"));
        let narrow = screen(&loaded_state(), MIN_WIDTH, MIN_HEIGHT);
        assert!(narrow.contains("uuid 11111111…5555"));
        assert!(narrow.contains("scanned 2026-12-29"));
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
        assert!(text.contains("timeline"));
        assert!(text.contains("delete commands"));
        assert!(text.contains("? help"));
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
    fn tiny_terminal_shows_too_small_message() {
        let state = loaded_state();
        let text = screen(&state, 40, 10);
        assert!(text.contains("terminal too small"));
        assert!(text.contains("40x10"));
        assert!(!text.contains("uuid"));
    }

    #[test]
    fn loaded_screen_fits_120x40() {
        let state = loaded_state();
        let text = screen(&state, 120, 40);
        assert!(text.contains("Why is this disk full?"));
    }

    #[test]
    fn large_index_renders_quickly() {
        use crate::app::View;
        use lastref_core::{Filesystem, Group, Index, Snapshot, Totals};
        use std::time::Instant;

        let mut snapshots = Vec::new();
        for i in 0..150u64 {
            snapshots.push(Snapshot {
                id: format!("snapper:root:{i}"),
                root_id: 1000 + i,
                parent_root_id: None,
                source_root_id: None,
                parent_uuid: None,
                path: format!("/.snapshots/{i}/snapshot"),
                manager: "snapper".to_string(),
                config: Some("root".to_string()),
                display_name: i.to_string(),
                timestamp: Some(format!(
                    "2026-01-{:02}T{:02}:{:02}:00Z",
                    1 + (i % 28),
                    i % 24,
                    i % 60
                )),
                description: Some(format!("snapshot {i}")),
            });
        }
        let mut groups = Vec::new();
        for i in 0..500u64 {
            let a = 1000 + (i % 150);
            let b = 1000 + ((i * 7 + 3) % 150);
            let mut owners = vec![a];
            if b != a {
                owners.push(b);
            }
            owners.sort_unstable();
            owners.dedup();
            groups.push(Group {
                owners,
                bytes: 4096 + i * 512,
            });
        }
        let index = Index {
            scanned_at: "2026-12-29T12:00:00Z".to_string(),
            filesystem: Filesystem {
                uuid: "11111111-2222-3333-4444-555555555555".to_string(),
                mountpoint: "/".to_string(),
                generation_start: 1,
                generation_end: 1,
                stale: false,
            },
            snapshots,
            live_roots: Vec::new(),
            totals: Totals::default(),
            groups,
            metadata_groups: Vec::new(),
            files: Vec::new(),
        };
        let mut state = AppState::loaded(IndexSource::Stdin, index, Vec::new(), None);
        {
            let loaded = state.loaded.as_mut().unwrap();
            loaded.view = View::Timeline;
            loaded.timeline.selection.extend(1000..1150);
        }
        let started = Instant::now();
        let text = screen(&state, 120, 40);
        let elapsed = started.elapsed();
        eprintln!("large index render elapsed: {elapsed:?}");
        assert!(text.contains("Timeline (150 snapshots)"));
        assert!(text.contains("Selected 150/150"));
        assert!(elapsed.as_millis() < 500, "render took {elapsed:?}");
    }
}
