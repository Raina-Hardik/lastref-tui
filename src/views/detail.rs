//! Detail view: file/folder drill-down with a responsive side panel.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Wrap};

use crate::app::LoadedState;
use crate::format::format_bytes;
use crate::model_view::{DetailEntry, DetailEntryKind};
use crate::views::{pad_width, safe_text, theme, truncate_width};

pub fn render(frame: &mut Frame, area: Rect, loaded: &LoadedState) {
    if !loaded.index.has_detail() {
        render_missing_detail(frame, area);
        return;
    }
    if loaded.detail.roots.is_empty() || loaded.detail.root_id.is_none() {
        render_message_block(
            frame,
            area,
            "Detail",
            &[
                "No file detail records in this index.",
                "",
                "Rescan with `lastref scan --detail` to populate per-file records.",
            ],
        );
        return;
    }

    let [meta_area, body_area] =
        Layout::vertical([Constraint::Length(4), Constraint::Min(6)]).areas(area);
    render_meta(frame, meta_area, loaded);
    let [list_area, info_area] =
        Layout::horizontal([Constraint::Percentage(58), Constraint::Percentage(42)])
            .spacing(1)
            .areas(body_area);
    render_list(frame, list_area, loaded);
    render_info(frame, info_area, loaded);
}

fn render_missing_detail(frame: &mut Frame, area: Rect) {
    render_message_block(
        frame,
        area,
        "Detail unavailable",
        &[
            "This index has no detail data.",
            "",
            "Rescan with: lastref scan --detail --output <file>",
            "",
            "Opening, timeline, and suggestions views still work without detail data.",
        ],
    );
}

fn render_message_block(frame: &mut Frame, area: Rect, title: &str, lines: &[&str]) {
    let popup = crate::views::centered_rect(
        area.width.saturating_sub(4).clamp(56, 84),
        (lines.len() as u16 + 6).clamp(9, area.height),
        area,
    );
    let block = theme::panel(theme::panel_title(title, true), true);
    let inner = block.inner(popup);
    frame.render_widget(block, popup);
    let lines: Vec<Line> = lines
        .iter()
        .map(|line| {
            if line.is_empty() {
                Line::raw("")
            } else {
                Line::from(Span::raw(*line))
            }
        })
        .collect();
    frame.render_widget(
        Paragraph::new(lines).wrap(Wrap { trim: false }).centered(),
        inner,
    );
}

fn render_meta(frame: &mut Frame, area: Rect, loaded: &LoadedState) {
    let detail = &loaded.detail;
    let block = theme::panel(theme::panel_title("Detail", true), true);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let width = inner.width as usize;

    let root_line = match detail.root_info().and_then(|info| {
        detail
            .roots
            .iter()
            .position(|root| root.root_id == info.root_id)
            .map(|position| (position, info))
    }) {
        Some((position, info)) => format!(
            "‹ Root {}/{} › {} · {} {} · {} · {}",
            position + 1,
            detail.roots.len(),
            safe_text(&info.label),
            info.file_count,
            if info.file_count == 1 {
                "file"
            } else {
                "files"
            },
            format_bytes(info.total_bytes),
            safe_text(&info.path),
        ),
        None => "Root: (none)".to_string(),
    };
    let root_line = Line::from(Span::styled(
        truncate_width(&root_line, width),
        Style::new().add_modifier(Modifier::BOLD),
    ));

    let dir_display = if detail.dir.is_empty() {
        "/".to_string()
    } else {
        safe_text(&detail.dir)
    };
    let filter_line = if detail.editing_filter {
        format!(
            "Filter [editing; Enter done, Esc clear]: {}   Dir: {dir_display}",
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
    let filter_line = Line::from(Span::styled(
        truncate_width(&filter_line, width),
        theme::muted(),
    ));

    frame.render_widget(Paragraph::new(vec![root_line, filter_line]), inner);
}

fn render_list(frame: &mut Frame, area: Rect, loaded: &LoadedState) {
    let detail = &loaded.detail;
    let entry_word = if detail.entries.len() == 1 {
        "entry"
    } else {
        "entries"
    };
    let title = Line::from(vec![
        Span::styled(" Files ", theme::accent()),
        Span::styled(
            format!("· {} {entry_word} ", detail.entries.len()),
            theme::muted(),
        ),
    ]);
    let block = theme::panel(title, true);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if detail.entries.is_empty() {
        let message = if detail.filter.trim().is_empty() {
            "No files in this directory."
        } else {
            "No entries match the filter."
        };
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(message, theme::muted()))).centered(),
            inner,
        );
        return;
    }

    let rows = inner.height as usize;
    if rows == 0 {
        return;
    }
    let width = inner.width as usize;
    let wide = width >= 56;

    let mut lines = Vec::new();
    if rows >= 2 {
        let header = if wide {
            format!(
                "  {} {:>10} {:>10} {:>10}",
                pad_width("Name", 18),
                "Size",
                "Excl",
                "Shared"
            )
        } else {
            format!(
                "  {} {:>10}",
                pad_width("Name", width.saturating_sub(13)),
                "Size"
            )
        };
        lines.push(Line::from(Span::styled(
            truncate_width(&header, width),
            theme::muted(),
        )));
    }
    let row_budget = rows.saturating_sub(lines.len());
    let start = detail
        .focus
        .saturating_sub(row_budget / 2)
        .min(detail.entries.len().saturating_sub(row_budget));

    for (index, entry) in detail
        .entries
        .iter()
        .enumerate()
        .skip(start)
        .take(row_budget)
    {
        lines.push(entry_line(entry, index == detail.focus, width, wide));
    }
    frame.render_widget(Paragraph::new(lines), inner);
}

fn entry_line(entry: &DetailEntry, focused: bool, width: usize, wide: bool) -> Line<'static> {
    let focus_marker = if focused { '▸' } else { ' ' };
    let kind = match entry.kind {
        DetailEntryKind::Folder { .. } => "[D]",
        DetailEntryKind::File { .. } => "[F]",
    };
    let raw = if wide {
        let name = pad_width(&entry.name, 18);
        format!(
            "{focus_marker} {kind} {name} {:>10} {:>10} {:>10}",
            format_bytes(entry.bytes),
            format_bytes(entry.exclusive_bytes),
            format_bytes(entry.shared_bytes)
        )
    } else {
        let name_width = width.saturating_sub(2 + 3 + 1 + 11).clamp(8, 18);
        let name = pad_width(&entry.name, name_width);
        format!(
            "{focus_marker} {kind} {name} {:>10}",
            format_bytes(entry.bytes)
        )
    };
    let row = truncate_width(&raw, width);
    if focused {
        Line::from(Span::styled(row, theme::selected_row()))
    } else {
        let kind_style = match entry.kind {
            DetailEntryKind::Folder { .. } => theme::accent(),
            DetailEntryKind::File { .. } => theme::muted(),
        };
        let body: String = row.chars().skip(6).collect();
        Line::from(vec![
            Span::styled(format!("{focus_marker} "), theme::muted()),
            Span::styled(format!("{kind} "), kind_style),
            Span::raw(body),
        ])
    }
}

fn render_info(frame: &mut Frame, area: Rect, loaded: &LoadedState) {
    let block = theme::panel(theme::panel_title("Focused entry", true), true);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let Some(entry) = loaded.detail.focused_entry() else {
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(
                "No entry focused.",
                theme::muted(),
            )))
            .centered(),
            inner,
        );
        return;
    };

    let context = match entry.kind {
        DetailEntryKind::Folder { file_count } => format!(
            "Folder · {file_count} file(s) recursively; shared bytes repeat per referencing file/root, hardlinks per path"
        ),
        DetailEntryKind::File { root_id } => format!(
            "File · root {root_id}; descriptive bytes only (selection totals come from extent groups)"
        ),
    };
    let lines = vec![
        Line::from(Span::styled("Path", theme::muted())),
        Line::from(Span::styled(
            safe_text(&entry.path),
            Style::new().add_modifier(Modifier::BOLD),
        )),
        Line::raw(""),
        Line::from(format!("Size: {}", format_bytes(entry.bytes))),
        Line::from(format!(
            "Exclusive: {}",
            format_bytes(entry.exclusive_bytes)
        )),
        Line::from(format!("Shared: {}", format_bytes(entry.shared_bytes))),
        Line::raw(""),
        Line::from(Span::styled(context, theme::muted())),
    ];
    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), inner);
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
        let mut state = AppState::loaded(IndexSource::Stdin, fixture(), Vec::new(), None);
        state.handle_key(key(crossterm::event::KeyCode::Char('2')));
        state.handle_key(key(crossterm::event::KeyCode::Char('4')));
        assert_eq!(state.loaded.as_ref().unwrap().detail.root_id, Some(257));
        let text = render_screen(&state, 80, 24);
        assert!(text.contains("Detail"));
        assert!(text.contains("1 [snapper/root]"));
        assert!(text.contains("/.snapshots/1/snapshot"));
        assert!(text.contains("/file.bin"));
        assert!(text.contains("Size: 8.0 KiB"));
    }

    #[test]
    fn detail_view_lists_folders_and_files_with_sizes() {
        let mut state = detail_state(fixture());
        {
            let loaded = state.loaded.as_mut().unwrap();
            loaded.detail.select_root(&loaded.index, Some(256));
        }
        let text = render_screen(&state, 80, 24);
        assert!(text.contains("[F] file.bin"), "{text}");
        assert!(text.contains("[D] dir"), "{text}");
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
        assert!(text.contains("Detail"));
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
        assert!(text.contains("Detail"));
        assert!(text.contains("50 entries"));
        assert!(aggregate_elapsed.as_millis() < 500);
        assert!(render_elapsed.as_millis() < 100);
    }
}
