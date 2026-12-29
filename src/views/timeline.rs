//! Timeline view: snapshot list, selection, and focused detail.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};

use crate::app::LoadedState;
use crate::format::format_timestamp;
use crate::model_view::LogicalSnapshot;
use crate::views::{accent_style, pad_width, safe_text, truncate_width};

pub fn render(frame: &mut Frame, area: Rect, loaded: &LoadedState) {
    let timeline = &loaded.timeline;
    if timeline.items.is_empty() {
        let lines = vec![
            Line::raw("No snapshots in this index."),
            Line::raw(""),
            Line::raw("Configure Snapper or Timeshift on the scanned machine and rescan."),
        ];
        let block = Block::bordered().title(" Timeline ");
        let inner = block.inner(area);
        frame.render_widget(block, area);
        frame.render_widget(Paragraph::new(lines), inner);
        return;
    }

    let [list_area, detail_area] =
        Layout::vertical([Constraint::Min(3), Constraint::Length(7)]).areas(area);
    render_list(frame, list_area, loaded);
    render_detail(frame, detail_area, loaded);
}

fn render_list(frame: &mut Frame, area: Rect, loaded: &LoadedState) {
    let timeline = &loaded.timeline;
    let block = Block::bordered().title(format!(" Timeline ({} snapshots) ", timeline.items.len()));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let rows = inner.height as usize;
    if rows == 0 {
        return;
    }
    let start = timeline
        .focus
        .saturating_sub(rows / 2)
        .min(timeline.items.len().saturating_sub(rows));

    let mut lines = Vec::new();
    for (index, item) in timeline.items.iter().enumerate().skip(start).take(rows) {
        let selection_marker = if item.is_fully_selected(&timeline.selection) {
            "[x]"
        } else if item.is_partially_selected(&timeline.selection) {
            "[~]"
        } else {
            "[ ]"
        };
        let focus_marker = if index == timeline.focus { '>' } else { ' ' };
        let name = pad_width(&item.display_name, 16);
        let manager = pad_width(&item.manager_label(), 12);
        let timestamp = format_timestamp(item.timestamp.as_deref());
        let roots_note = if item.roots.len() > 1 {
            format!(" ({} roots)", item.roots.len())
        } else {
            String::new()
        };
        let mut row =
            format!("{focus_marker} {selection_marker} {name} {manager} {timestamp}{roots_note}");
        if let Some(description) = &item.description {
            let trimmed = safe_text(description);
            let trimmed = trimmed.trim();
            if !trimmed.is_empty() {
                row.push_str("  ");
                row.push_str(trimmed);
            }
        }
        let row = truncate_width(&row, inner.width as usize);
        let line = if index == timeline.focus {
            Line::from(Span::styled(row, accent_style()))
        } else {
            Line::from(row)
        };
        lines.push(line);
    }
    frame.render_widget(Paragraph::new(lines), inner);
}

fn render_detail(frame: &mut Frame, area: Rect, loaded: &LoadedState) {
    let timeline = &loaded.timeline;
    let Some(item) = timeline.focused() else {
        return;
    };
    let block = Block::bordered().title(" Focused snapshot ");
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let state_label = if item.is_fully_selected(&timeline.selection) {
        "[x] selected"
    } else if item.is_partially_selected(&timeline.selection) {
        "[~] partially selected"
    } else {
        "[ ] not selected"
    };
    let description = item
        .description
        .as_deref()
        .map(safe_text)
        .map(|text| text.trim().to_string())
        .filter(|text| !text.is_empty())
        .unwrap_or_else(|| "(none)".to_string());
    let mut raw_lines = vec![
        format!("Name: {}  {state_label}", safe_text(&item.display_name)),
        format!(
            "{}   {}",
            safe_text(&item.manager_label()),
            format_timestamp(item.timestamp.as_deref())
        ),
        format!("Description: {description}"),
    ];
    append_root_lines(
        &mut raw_lines,
        item,
        inner.height.saturating_sub(3) as usize,
    );
    let width = inner.width as usize;
    let lines: Vec<Line> = raw_lines
        .into_iter()
        .map(|line| Line::from(truncate_width(&line, width)))
        .collect();
    frame.render_widget(Paragraph::new(lines), inner);
}

fn append_root_lines(lines: &mut Vec<String>, item: &LogicalSnapshot, max_lines: usize) {
    if max_lines == 0 {
        return;
    }
    let total = item.roots.len();
    for (index, root) in item.roots.iter().enumerate() {
        if index >= max_lines {
            let remaining = total.saturating_sub(index);
            if index > 0 {
                lines.pop();
            }
            lines.push(format!("… +{remaining} more root(s)"));
            return;
        }
        lines.push(format!("root {}: {}", root.root_id, safe_text(&root.path)));
    }
}

#[cfg(test)]
mod tests {
    use crate::app::{AppState, View};
    use crate::source::IndexSource;
    use crate::views::{MIN_HEIGHT, MIN_WIDTH, render_screen};
    use lastref_core::{Filesystem, Index, Snapshot, Totals};

    const V2_FIXTURE: &str = include_str!("../../tests/fixtures/snapper-v2.jsonl");

    fn fixture() -> Index {
        lastref_core::read_index_str(V2_FIXTURE).unwrap()
    }

    fn timeline_state(index: Index) -> AppState {
        let mut state = AppState::loaded(IndexSource::Stdin, index, Vec::new(), None);
        let loaded = state.loaded.as_mut().unwrap();
        loaded.view = View::Timeline;
        state
    }

    fn snapper(root_id: u64, display_name: &str, timestamp: &str) -> Snapshot {
        Snapshot {
            id: format!("snapper:{root_id}"),
            root_id,
            parent_root_id: None,
            source_root_id: None,
            parent_uuid: None,
            path: format!("/.snapshots/{display_name}/snapshot"),
            manager: "snapper".to_string(),
            config: Some("root".to_string()),
            display_name: display_name.to_string(),
            timestamp: Some(timestamp.to_string()),
            description: None,
        }
    }

    fn timeshift(
        root_id: u64,
        display_name: &str,
        timestamp: &str,
        path: &str,
        description: Option<&str>,
    ) -> Snapshot {
        Snapshot {
            id: format!("timeshift:{root_id}"),
            root_id,
            parent_root_id: None,
            source_root_id: None,
            parent_uuid: None,
            path: path.to_string(),
            manager: "timeshift".to_string(),
            config: None,
            display_name: display_name.to_string(),
            timestamp: Some(timestamp.to_string()),
            description: description.map(str::to_string),
        }
    }

    fn empty_index(snapshots: Vec<Snapshot>) -> Index {
        Index {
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
            groups: Vec::new(),
            metadata_groups: Vec::new(),
            files: Vec::new(),
        }
    }

    #[test]
    fn timeline_lists_snapshots_and_status() {
        let state = timeline_state(fixture());
        let text = render_screen(&state, 80, 24);
        assert!(text.contains("Timeline (2 snapshots)"));
        assert!(text.contains("[ ] 1"));
        assert!(text.contains("snapper/root"));
        assert!(text.contains("2026-12-29 11:00"));
        assert!(text.contains("Focused snapshot"));
        assert!(text.contains("Selected 0/2"));
        assert!(text.contains("freed 0 B"));
    }

    #[test]
    fn selected_snapshot_shows_marker_freed_total_and_remaining() {
        let mut state = timeline_state(fixture());
        state.handle_key(crossterm::event::KeyEvent::new(
            crossterm::event::KeyCode::Char(' '),
            crossterm::event::KeyModifiers::NONE,
        ));
        let text = render_screen(&state, 80, 24);
        assert!(text.contains("[x] 1"));
        assert!(text.contains("Selected 1/2"));
        assert!(text.contains("freed 2.0 KiB"));
        assert!(text.contains("data 16.0 KiB → 14.0 KiB"));
        assert!(text.contains("[x] selected"));
    }

    #[test]
    fn timeshift_group_shows_roots_and_partial_marker() {
        let index = empty_index(vec![
            timeshift(
                300,
                "2026-01-02_10-00-00",
                "2026-01-02T10:00:00Z",
                "/timeshift-btrfs/snapshots/2026-01-02_10-00-00/@",
                Some("weekly"),
            ),
            timeshift(
                301,
                "2026-01-02_10-00-00",
                "2026-01-02T10:00:00Z",
                "/timeshift-btrfs/snapshots/2026-01-02_10-00-00/@home",
                None,
            ),
        ]);
        let mut state = timeline_state(index);
        {
            let loaded = state.loaded.as_mut().unwrap();
            loaded.timeline.selection.insert(300);
        }
        let text = render_screen(&state, 80, 24);
        assert!(text.contains("(2 roots)"));
        assert!(text.contains("[~]"));
        assert!(text.contains("weekly"));
        assert!(text.contains("root 300:"));
        assert!(text.contains("root 301:"));
        assert!(text.contains("(+1 partial)"));
    }

    #[test]
    fn focused_snapshot_scrolls_long_list() {
        let snapshots: Vec<Snapshot> = (0..30)
            .map(|i| {
                snapper(
                    100 + i,
                    &format!("{i}"),
                    &format!("2026-01-01T00:{:02}:00Z", i),
                )
            })
            .collect();
        let mut state = timeline_state(empty_index(snapshots));
        state.loaded.as_mut().unwrap().timeline.focus = 20;
        let text = render_screen(&state, 80, 24);
        assert!(text.contains("> [ ] 20"));
        assert!(text.contains("Name: 20"));
        assert!(!text.contains("[ ] 0 "));
    }

    #[test]
    fn empty_timeline_shows_empty_state() {
        let state = timeline_state(empty_index(Vec::new()));
        let text = render_screen(&state, 80, 24);
        assert!(text.contains("No snapshots in this index"));
        assert!(text.contains("Configure Snapper or Timeshift"));
    }

    #[test]
    fn timeline_fits_minimum_size() {
        let state = timeline_state(fixture());
        let text = render_screen(&state, MIN_WIDTH, MIN_HEIGHT);
        assert!(text.contains("Timeline (2 snapshots)"));
        assert!(text.contains("Focused snapshot"));
    }
}
