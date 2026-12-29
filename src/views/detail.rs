//! Detail view: per-file/folder drill-down from core `FileDetail` records.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};

use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};

use crate::app::LoadedState;
use crate::format::format_bytes;
use crate::model_view::{DetailEntry, DetailEntryKind};
use crate::views::{accent_style, pad_width, safe_text, truncate_width};

pub fn render(frame: &mut Frame, area: Rect, loaded: &LoadedState) {
    if !loaded.index.has_detail() {
        render_missing_detail(frame, area);
        return;
    }
    if loaded.detail.roots.is_empty() || loaded.detail.root_id.is_none() {
        render_message_block(
            frame,
            area,
            " Detail ",
            &[
                "No file detail records in this index.",
                "",
                "Rescan with `lastref scan --detail` to populate per-file records.",
            ],
        );
        return;
    }

    let [meta_area, list_area, info_area] = Layout::vertical([
        Constraint::Length(2),
        Constraint::Min(3),
        Constraint::Length(5),
    ])
    .areas(area);

    render_meta(frame, meta_area, loaded);
    render_list(frame, list_area, loaded);
    render_info(frame, info_area, loaded);
}

fn render_missing_detail(frame: &mut Frame, area: Rect) {
    render_message_block(
        frame,
        area,
        " Detail unavailable ",
        &[
            "This index has no detail data.",
            "",
            "Rescan with: lastref scan --detail --output <file>",
            "",
            "The opening, timeline, and suggestions views still work without detail data.",
        ],
    );
}

fn render_message_block(frame: &mut Frame, area: Rect, title: &str, lines: &[&str]) {
    let lines: Vec<Line> = lines.iter().map(|line| Line::raw(*line)).collect();
    let block = Block::bordered().title(title.to_string());
    let inner = block.inner(area);
    frame.render_widget(block, area);
    frame.render_widget(Paragraph::new(lines), inner);
}

fn render_meta(frame: &mut Frame, area: Rect, loaded: &LoadedState) {
    let [first, second] =
        Layout::vertical([Constraint::Length(1), Constraint::Length(1)]).areas(area);
    let detail = &loaded.detail;
    let root_line = match detail.root_info().and_then(|info| {
        detail
            .roots
            .iter()
            .position(|root| root.root_id == info.root_id)
            .map(|position| (position, info))
    }) {
        Some((position, info)) => format!(
            "Root {}/{}: {}  ({} files, {})  {}",
            position + 1,
            detail.roots.len(),
            safe_text(&info.label),
            info.file_count,
            format_bytes(info.total_bytes),
            safe_text(&info.path),
        ),
        None => "Root: (none)".to_string(),
    };
    let width = first.width as usize;
    frame.render_widget(
        Paragraph::new(Line::from(truncate_width(&root_line, width))),
        first,
    );

    let dir_display = if detail.dir.is_empty() {
        "/".to_string()
    } else {
        safe_text(&detail.dir)
    };
    let line = if detail.editing_filter {
        format!(
            "Filter [editing; Enter done, Esc clear]: {}   ({dir_display})",
            safe_text(&detail.filter)
        )
    } else {
        let filter_display = if detail.filter.is_empty() {
            "(none)".to_string()
        } else {
            format!("\"{}\"", truncate_width(&detail.filter, 18))
        };
        format!(
            "Dir: {dir_display}   Sort: {}   Filter: {filter_display}   [/] root  s sort",
            detail.sort.label()
        )
    };
    let width = second.width as usize;
    frame.render_widget(
        Paragraph::new(Line::from(truncate_width(&line, width))),
        second,
    );
}

fn render_list(frame: &mut Frame, area: Rect, loaded: &LoadedState) {
    let detail = &loaded.detail;
    let block = Block::bordered().title(format!(" Detail: {} entries ", detail.entries.len()));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if detail.entries.is_empty() {
        let message = if detail.filter.trim().is_empty() {
            "No files in this directory."
        } else {
            "No entries match the filter."
        };
        frame.render_widget(Paragraph::new(Line::from(message)), inner);
        return;
    }

    let rows = inner.height as usize;
    if rows == 0 {
        return;
    }
    let start = detail
        .focus
        .saturating_sub(rows / 2)
        .min(detail.entries.len().saturating_sub(rows));
    let mut lines = Vec::new();
    for (index, entry) in detail.entries.iter().enumerate().skip(start).take(rows) {
        lines.push(entry_line(
            entry,
            index == detail.focus,
            inner.width as usize,
        ));
    }
    frame.render_widget(Paragraph::new(lines), inner);
}

fn entry_line(entry: &DetailEntry, focused: bool, width: usize) -> Line<'static> {
    let focus_marker = if focused { '>' } else { ' ' };
    let kind = match entry.kind {
        DetailEntryKind::Folder { .. } => "D",
        DetailEntryKind::File { .. } => "F",
    };
    let name = pad_width(&entry.name, 16);
    let raw = format!(
        "{focus_marker} [{kind}] {name} {:>10} {:>10} {:>10}",
        format_bytes(entry.bytes),
        format_bytes(entry.exclusive_bytes),
        format_bytes(entry.shared_bytes)
    );
    let row = truncate_width(&raw, width);
    if focused {
        Line::from(Span::styled(row, accent_style()))
    } else {
        Line::from(row)
    }
}

fn render_info(frame: &mut Frame, area: Rect, loaded: &LoadedState) {
    let block = Block::bordered().title(" Focused entry ");
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let Some(entry) = loaded.detail.focused_entry() else {
        frame.render_widget(Paragraph::new(Line::from("No entry focused.")), inner);
        return;
    };

    let context = match entry.kind {
        DetailEntryKind::Folder { file_count } => format!(
            "Folder: {file_count} file(s) recursively; shared bytes repeat per referencing file/root, hardlinks per path"
        ),
        DetailEntryKind::File { root_id } => format!(
            "File: root {root_id}; descriptive bytes only (selection totals come from extent groups)"
        ),
    };
    let width = inner.width as usize;
    let lines = vec![
        Line::from(truncate_width(
            &format!("Path: {}", safe_text(&entry.path)),
            width,
        )),
        Line::from(truncate_width(
            &format!(
                "Size: {}   Exclusive: {}   Shared: {}",
                format_bytes(entry.bytes),
                format_bytes(entry.exclusive_bytes),
                format_bytes(entry.shared_bytes),
            ),
            width,
        )),
        Line::from(truncate_width(&context, width)),
    ];
    frame.render_widget(Paragraph::new(lines), inner);
}

#[cfg(test)]
mod tests {
    use crate::app::{AppState, View};
    use crate::source::IndexSource;
    use crate::views::{MIN_HEIGHT, MIN_WIDTH, render_screen};
    use lastref_core::Index;

    const V2_FIXTURE: &str = include_str!("../../tests/fixtures/snapper-v2.jsonl");

    fn fixture() -> Index {
        lastref_core::read_index_str(V2_FIXTURE).unwrap()
    }

    fn detail_state(index: Index) -> AppState {
        let mut state = AppState::loaded(IndexSource::Stdin, index, Vec::new(), None);
        state.handle_key(crossterm::event::KeyEvent::new(
            crossterm::event::KeyCode::Char('4'),
            crossterm::event::KeyModifiers::NONE,
        ));
        assert_eq!(state.loaded.as_ref().unwrap().view, View::Detail);
        state
    }

    fn key(code: crossterm::event::KeyCode) -> crossterm::event::KeyEvent {
        crossterm::event::KeyEvent::new(code, crossterm::event::KeyModifiers::NONE)
    }

    #[test]
    fn detail_view_focuses_snapshot_root_from_timeline() {
        // Focus snapshot 1 on the timeline, then open detail.
        let mut state = AppState::loaded(IndexSource::Stdin, fixture(), Vec::new(), None);
        state.handle_key(key(crossterm::event::KeyCode::Char('2')));
        state.handle_key(key(crossterm::event::KeyCode::Char('4')));
        assert_eq!(
            state.loaded.as_ref().unwrap().detail.root_id,
            Some(257),
            "snapshot 1's root should be preferred over the live root"
        );
        let text = render_screen(&state, 80, 24);
        assert!(text.contains("Detail view") || text.contains("Detail:"));
        assert!(text.contains("Root"));
        assert!(text.contains("1 [snapper/root]"));
        assert!(text.contains("/.snapshots/1/snapshot"));
        assert!(text.contains("/file.bin"));
        assert!(text.contains("Size: 8.0 KiB"));
    }

    #[test]
    fn detail_view_lists_folders_and_files_with_sizes() {
        let mut state = detail_state(fixture());
        // Default prefers live root 256 (focused timeline is root 257? ensure logic chose focused snapshot 257).
        // Switch to live root explicitly with '['/'[' or find it via cycling.
        {
            let loaded = state.loaded.as_mut().unwrap();
            loaded.detail.select_root(&loaded.index, Some(256));
        }
        let text = render_screen(&state, 80, 24);
        assert!(text.contains("[F] file.bin"));
        assert!(text.contains("[D] dir"));
        assert!(text.contains("8.0 KiB"));
        assert!(text.contains("2.0 KiB"));
        assert!(text.contains("Focused entry"));
        assert!(text.contains("Exclusive:"));
        assert!(text.contains("Shared:"));
    }

    #[test]
    fn detail_view_missing_detail_placeholder() {
        let mut index = fixture();
        index.files.clear();
        let state = detail_state(index);
        let text = render_screen(&state, 80, 24);
        assert!(text.contains("This index has no detail data"));
        assert!(text.contains("lastref scan --detail"));
        assert!(text.contains("still work without detail data"));
    }

    #[test]
    fn detail_view_empty_root_shows_empty_state_and_stays_usable() {
        let mut index = fixture();
        index.files.retain(|file| file.root_id == 256);
        let mut state = detail_state(index);
        assert_eq!(state.loaded.as_ref().unwrap().detail.root_id, Some(256));
        let loaded = state.loaded.as_mut().unwrap();
        loaded.detail.dir = "/dir".to_string();
        loaded.detail.filter = "nope".to_string();
        loaded.detail.refresh_entries(&loaded.index);
        let text = render_screen(&state, 80, 24);
        assert!(text.contains("No entries match the filter"));
        assert!(text.contains("Focused entry"));
    }

    #[test]
    fn detail_view_fits_minimum_size() {
        let state = detail_state(fixture());
        let text = render_screen(&state, MIN_WIDTH, MIN_HEIGHT);
        assert!(text.contains("Root"));
        assert!(text.contains("Detail:"));
        assert!(text.contains("Focused entry"));
    }

    #[test]
    fn large_detail_root_renders_quickly() {
        use lastref_core::{FileDetail, Filesystem, Index, Snapshot, Totals};
        use std::time::Instant;

        let mut files = Vec::new();
        for i in 0..4000usize {
            files.push(FileDetail {
                root_id: 1,
                path: format!("/dir{}/sub{}/file{}.bin", i % 50, i % 7, i),
                bytes: 1 + (i as u64 % 4096),
                exclusive_bytes: (i as u64) % 1024,
                shared_bytes: (i as u64 % 4096) - ((i as u64) % 1024),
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
            snapshots: vec![Snapshot {
                id: "snapper:root:1".to_string(),
                root_id: 1,
                parent_root_id: None,
                source_root_id: None,
                parent_uuid: None,
                path: "/.snapshots/1/snapshot".to_string(),
                manager: "snapper".to_string(),
                config: Some("root".to_string()),
                display_name: "1".to_string(),
                timestamp: Some("2026-12-29T12:00:00Z".to_string()),
                description: None,
            }],
            live_roots: Vec::new(),
            totals: Totals::default(),
            groups: Vec::new(),
            metadata_groups: Vec::new(),
            files,
        };
        let started = Instant::now();
        let state = detail_state(index);
        let aggregate_elapsed = started.elapsed();
        let render_started = Instant::now();
        let text = render_screen(&state, 120, 40);
        let render_elapsed = render_started.elapsed();
        eprintln!("large detail: aggregate {aggregate_elapsed:?}, render {render_elapsed:?}");
        assert!(text.contains("Detail:"));
        assert!(text.contains("50 entries"));
        assert!(aggregate_elapsed.as_millis() < 500);
        assert!(render_elapsed.as_millis() < 100);
    }
}
