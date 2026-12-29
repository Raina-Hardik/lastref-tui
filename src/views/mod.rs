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
pub const MIN_WIDTH: u16 = 80;
/// Minimum terminal height; below this a "too small" message is shown.
pub const MIN_HEIGHT: u16 = 24;

/// Render the entire application frame.
pub fn render(frame: &mut Frame, state: &AppState) {
    let area = frame.area();
    if area.width < MIN_WIDTH || area.height < MIN_HEIGHT {
        render_too_small(frame, area);
        return;
    }

    if let Some(open) = state.open.as_ref() {
        render_open(frame, area, open, &state.recents, state.loaded.is_some());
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
    let mountpoint = safe_text(&filesystem.mountpoint);
    let uuid = safe_text(&filesystem.uuid);
    let scanned_at = safe_text(&index.scanned_at);
    let stale_suffix = if filesystem.stale { "  [STALE]" } else { "" };
    let full_rest = format!(" {mountpoint}  {uuid}  {scanned_at}{stale_suffix}");
    let full_width = " lastref ".len() + display_width(&full_rest);

    let spans = if full_width <= area.width as usize {
        let mut spans = vec![
            Span::styled(" lastref ", accent_style()),
            Span::raw(format!(" {mountpoint}  {uuid}  {scanned_at}")),
        ];
        if filesystem.stale {
            spans.push(Span::styled("  [STALE]", accent_style()));
        }
        spans
    } else {
        let scanned_date: String = scanned_at.chars().take(10).collect();
        let short = short_uuid(&uuid);
        let fixed = format!("  uuid {short}   scanned {scanned_date}{stale_suffix}");
        let brand_width = display_width(" lastref ");
        let available_mount = (area.width as usize)
            .saturating_sub(brand_width + 1 + display_width(&fixed))
            .max(1);
        let mountpoint = truncate_width(&mountpoint, available_mount);
        let mut spans = vec![
            Span::styled(" lastref ", accent_style()),
            Span::raw(format!(
                " {mountpoint}  uuid {short}   scanned {scanned_date}"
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
            format!("{prefix} {}", safe_text(&notice.message)),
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
    let partial_text = if partial > 0 {
        format!(" (+{partial} partial)")
    } else {
        String::new()
    };
    let text = format!(
        "Selected {fully_selected}/{total_items}{partial_text} · freed {} + {} meta · data {} → {}",
        format_bytes(freed),
        format_bytes(freed_metadata),
        format_bytes(index.totals.data_used_bytes),
        format_bytes(remaining),
    );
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

fn render_open(
    frame: &mut Frame,
    area: Rect,
    open: &OpenState,
    recents: &[PathBuf],
    has_loaded_index: bool,
) {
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

    let block = Block::bordered().title(" Open index ");
    let inner = block.inner(body);
    frame.render_widget(block, body);
    let width = inner.width as usize;

    let mut lines = vec![
        Line::raw("Open a lastref JSONL index file."),
        Line::raw("Path (or '-' for stdin; empty path + Enter loads selected recent):"),
        Line::from(Span::styled(
            truncate_width(&format!("> {}_", open.input), width),
            Style::new().add_modifier(Modifier::REVERSED),
        )),
        Line::raw(""),
    ];
    if let Some(error) = &open.error {
        lines.push(Line::from(Span::styled(
            format!("! {}", safe_text(error)),
            Style::new().add_modifier(Modifier::BOLD),
        )));
        lines.push(Line::raw(""));
    }
    lines.push(Line::raw("Recent indexes (Tab/Up/Down selects):"));
    if recents.is_empty() {
        lines.push(Line::raw("  (none yet)"));
    } else {
        let selected = open
            .recent_cursor
            .unwrap_or(0)
            .min(recents.len().saturating_sub(1));
        for (position, path) in recents.iter().enumerate() {
            let marker = if position == selected { '>' } else { ' ' };
            lines.push(Line::from(truncate_width(
                &format!(" {marker} {}. {}", position + 1, path.display()),
                width,
            )));
        }
    }

    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), inner);

    let footer_keys = if has_loaded_index {
        " Enter load   Tab/Up/Down recent   Backspace edit   Esc back "
    } else {
        " Enter load   Tab/Up/Down recent   Backspace edit   Esc quit "
    };
    render_footer(frame, footer, footer_keys);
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

/// Replace control characters so untrusted index text cannot inject terminal
/// escape sequences or line breaks.
pub(crate) fn safe_text(text: &str) -> String {
    crate::format::sanitize_text(text)
}

/// Rendered display width of `text` in terminal cells.
pub(crate) fn display_width(text: &str) -> usize {
    Span::raw(text).width()
}

/// Truncate `text` to at most `max_width` terminal cells, appending an ellipsis
/// when truncated. Control characters are sanitized.
pub(crate) fn truncate_width(text: &str, max_width: usize) -> String {
    let text = safe_text(text);
    if display_width(&text) <= max_width {
        return text;
    }
    if max_width == 0 {
        return String::new();
    }
    if max_width == 1 {
        return "…".to_string();
    }
    let budget = max_width - 1;
    let mut out = String::new();
    let mut used = 0usize;
    for ch in text.chars() {
        let mut buf = [0u8; 4];
        let encoded = ch.encode_utf8(&mut buf);
        let width = display_width(encoded);
        if used + width > budget {
            break;
        }
        out.push(ch);
        used += width;
    }
    out.push('…');
    out
}

/// Truncate and pad `text` to exactly `width` terminal cells.
pub(crate) fn pad_width(text: &str, width: usize) -> String {
    let mut out = truncate_width(text, width);
    let used = display_width(&out);
    if used < width {
        out.push_str(&" ".repeat(width - used));
    }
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

        let mut index = fixture();
        index.filesystem.mountpoint =
            "/mnt/a-very-long-mountpoint-name-that-forces-the-header-to-shrink".to_string();
        let state = AppState::loaded(IndexSource::Stdin, index, Vec::new(), None);
        let narrow = screen(&state, 80, 24);
        assert!(narrow.contains("uuid 11111111…5555"));
        assert!(narrow.contains("scanned 2026-12-29"));
    }

    #[test]
    fn width_helpers_handle_unicode_and_control_characters() {
        assert_eq!(display_width("abc"), 3);
        assert_eq!(display_width("日本"), 4);
        assert_eq!(pad_width("日本", 6), "日本  ");
        assert_eq!(display_width(&pad_width("日本", 6)), 6);
        assert_eq!(truncate_width("日本語データ", 5), "日本…");
        assert_eq!(display_width(&truncate_width("日本語データ", 5)), 5);
        assert_eq!(truncate_width("short", 10), "short");
        assert_eq!(truncate_width("abc", 1), "…");
        assert_eq!(truncate_width("abc", 0), "");
        let sanitized = truncate_width("a\x1b[2Jb", 40);
        assert!(!sanitized.contains('\x1b'));
        assert_eq!(safe_text("a\nb\x1bc"), "a b c");
    }

    #[test]
    fn untrusted_index_text_is_sanitized_in_rendering() {
        let mut index = fixture();
        index.snapshots[0].display_name = "evil\x1b[2J\nname".to_string();
        index.snapshots[0].description = Some("desc\x1b]0;pwn\x07".to_string());
        index.snapshots[0].path = "/.snapshots/\x1b[31mred/snapshot".to_string();
        index.files[0].path = "/\x1b[2Jevil.bin".to_string();
        let mut state = AppState::loaded(IndexSource::Stdin, index, Vec::new(), None);
        let key =
            |code| crossterm::event::KeyEvent::new(code, crossterm::event::KeyModifiers::NONE);

        let opening = screen(&state, 80, 24);
        state.handle_key(key(crossterm::event::KeyCode::Char('2')));
        let timeline = screen(&state, 80, 24);
        state.handle_key(key(crossterm::event::KeyCode::Char(' ')));
        state.handle_key(key(crossterm::event::KeyCode::Char('d')));
        let modal = screen(&state, 80, 24);
        state.handle_key(key(crossterm::event::KeyCode::Esc));
        state.handle_key(key(crossterm::event::KeyCode::Char('4')));
        state.handle_key(key(crossterm::event::KeyCode::Char('[')));
        let detail = screen(&state, 80, 24);

        for text in [opening, timeline, modal, detail] {
            assert!(!text.contains('\x1b'), "escape sequence leaked: {text:?}");
            assert!(!text.contains('\x07'), "bell leaked: {text:?}");
        }
    }

    #[test]
    fn sub_minimum_terminal_shows_too_small_message() {
        let state = loaded_state();
        let text = screen(&state, MIN_WIDTH - 1, MIN_HEIGHT - 1);
        assert!(text.contains("terminal too small"));
        assert!(text.contains("79x23"));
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
        assert!(text.contains("Open a lastref JSONL index file."));
        assert!(text.contains("Path (or '-' for stdin"));
        assert!(text.contains("/tmp/one.jsonl"));
        assert!(text.contains("/tmp/two.jsonl"));
        assert!(text.contains("> 1. /tmp/one.jsonl"));
        assert!(text.contains("Enter load"));
        assert!(text.contains("Tab/Up/Down recent"));
        assert!(text.contains("Esc quit"));
    }

    #[test]
    fn open_prompt_from_loaded_index_says_back() {
        let mut state = loaded_state();
        state.handle_key(crossterm::event::KeyEvent::new(
            crossterm::event::KeyCode::Char('o'),
            crossterm::event::KeyModifiers::NONE,
        ));
        assert!(state.open.is_some());
        let text = screen(&state, 80, 24);
        assert!(text.contains("Esc back"));
        assert!(!text.contains("Esc quit"));
    }

    #[test]
    fn open_screen_without_recents_shows_empty_state() {
        let state = AppState::open_prompt(Vec::new(), None);
        let text = screen(&state, 80, 24);
        assert!(text.contains("(none yet)"));
    }

    #[test]
    fn open_screen_shows_full_recent_list_at_minimum_size() {
        let recents: Vec<PathBuf> = (0..10)
            .map(|i| PathBuf::from(format!("/tmp/recent-{i}.jsonl")))
            .collect();
        let state = AppState::open_prompt(recents, None);
        let text = screen(&state, MIN_WIDTH, MIN_HEIGHT);
        for i in 0..10 {
            assert!(text.contains(&format!("/tmp/recent-{i}.jsonl")));
        }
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
