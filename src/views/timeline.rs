//! Timeline view: snapshot list beside the focused snapshot card.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Wrap};

use crate::app::LoadedState;
use crate::format::format_timestamp;
use crate::views::{pad_width, safe_text, theme, truncate_width};

pub fn render(frame: &mut Frame, area: Rect, loaded: &LoadedState) {
    let timeline = &loaded.timeline;
    if timeline.items.is_empty() {
        let block = theme::panel(theme::panel_title("Timeline", true), true);
        let inner = block.inner(area);
        frame.render_widget(block, area);
        let lines = vec![
            Line::from("No snapshots in this index."),
            Line::raw(""),
            Line::from("Configure Snapper or Timeshift on the scanned machine and rescan."),
        ];
        frame.render_widget(Paragraph::new(lines).centered(), inner);
        return;
    }

    let [list_area, detail_area] =
        Layout::horizontal([Constraint::Percentage(54), Constraint::Percentage(46)])
            .spacing(1)
            .areas(area);
    render_list(frame, list_area, loaded);
    render_detail(frame, detail_area, loaded);
}

fn render_list(frame: &mut Frame, area: Rect, loaded: &LoadedState) {
    let timeline = &loaded.timeline;
    let title = Line::from(vec![
        Span::styled(" Timeline ", theme::accent()),
        Span::styled(
            format!("· {} snapshots ", timeline.items.len()),
            theme::muted(),
        ),
    ]);
    let block = theme::panel(title, true);
    let inner = crate::views::pad_x(block.inner(area));
    frame.render_widget(block, area);

    let rows = inner.height as usize;
    if rows == 0 {
        return;
    }
    let start = timeline
        .focus
        .saturating_sub(rows / 2)
        .min(timeline.items.len().saturating_sub(rows));
    let width = inner.width as usize;
    let wide = width >= 58;

    let mut lines = Vec::new();
    for (index, item) in timeline.items.iter().enumerate().skip(start).take(rows) {
        let focused = index == timeline.focus;
        let marker = if focused { '▸' } else { ' ' };
        let selection_marker = if item.is_fully_selected(&timeline.selection) {
            "[x]"
        } else if item.is_partially_selected(&timeline.selection) {
            "[~]"
        } else {
            "[ ]"
        };
        let timestamp = format_timestamp(item.timestamp.as_deref());
        let roots_note = if item.roots.len() > 1 {
            format!(" ({})", item.roots.len())
        } else {
            String::new()
        };
        let row = if wide {
            let name = pad_width(&item.display_name, 16);
            let manager = pad_width(&item.manager_label(), 12);
            let mut text =
                format!("{marker} {selection_marker} {name} {manager} {timestamp}{roots_note}");
            if let Some(description) = &item.description {
                let trimmed = safe_text(description);
                let trimmed = trimmed.trim();
                if !trimmed.is_empty() {
                    text.push_str("  ");
                    text.push_str(trimmed);
                }
            }
            truncate_width(&text, width)
        } else {
            let date: String = timestamp.chars().take(16).collect();
            let name_width = width.saturating_sub(2 + 3 + 1 + 1 + date.chars().count());
            let name = pad_width(&item.display_name, name_width.clamp(8, 18));
            truncate_width(
                &format!("{marker} {selection_marker} {name} {date}{roots_note}"),
                width,
            )
        };

        let line = if focused {
            Line::from(Span::styled(row, theme::selected_row()))
        } else {
            let marker_style = match selection_marker {
                "[x]" => theme::success(),
                "[~]" => theme::warn(),
                _ => theme::muted(),
            };
            Line::from(vec![
                Span::styled(format!("{marker} "), theme::muted()),
                Span::styled(selection_marker.to_string(), marker_style),
                Span::raw(" "),
                Span::raw(row.chars().skip(6).collect::<String>()),
            ])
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
    let block = theme::panel(theme::panel_title("Focused snapshot", true), true);
    let inner = crate::views::pad_x(block.inner(area));
    frame.render_widget(block, area);

    let (state_label, state_style) = if item.is_fully_selected(&timeline.selection) {
        ("[x] selected", theme::success())
    } else if item.is_partially_selected(&timeline.selection) {
        ("[~] partially selected", theme::warn())
    } else {
        ("[ ] not selected", theme::muted())
    };

    let mut lines = vec![
        Line::from(vec![
            Span::styled("Name: ", theme::muted()),
            Span::styled(
                safe_text(&item.display_name),
                Style::new()
                    .fg(ratatui::style::Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw("  "),
            Span::styled(state_label, state_style),
        ]),
        Line::from(vec![
            Span::styled(
                format!("{}   ", safe_text(&item.manager_label())),
                theme::muted(),
            ),
            Span::raw(format_timestamp(item.timestamp.as_deref())),
        ]),
        Line::raw(""),
        Line::from(Span::styled("Description", theme::muted())),
        Line::from(
            item.description
                .as_deref()
                .map(safe_text)
                .map(|text| text.trim().to_string())
                .filter(|text| !text.is_empty())
                .unwrap_or_else(|| "(none)".to_string()),
        ),
        Line::raw(""),
        Line::from(Span::styled(
            format!("Roots ({})", item.roots.len()),
            theme::muted(),
        )),
    ];
    for root in &item.roots {
        lines.push(Line::from(vec![
            Span::styled("  ● ", theme::accent()),
            Span::raw(format!("{}  {}", root.root_id, safe_text(&root.path))),
        ]));
    }
    lines.push(Line::raw(""));
    lines.push(Line::from(Span::styled(
        "Space toggles selection · d shows delete commands",
        theme::muted(),
    )));

    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), inner);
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
        assert!(text.contains("Timeline"));
        assert!(text.contains("2 snapshots"));
        assert!(text.contains("[ ]"));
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
        assert!(text.contains("[x]"));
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
        assert!(text.contains("[~]"));
        assert!(text.contains("weekly"));
        assert!(text.contains("300"));
        assert!(text.contains("301"));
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
        assert!(text.contains("20"));
        assert!(text.contains("Name: 20"));
        assert!(!text.contains("Name: 0"));
    }

    #[test]
    fn empty_timeline_shows_empty_state() {
        let state = timeline_state(empty_index(Vec::new()));
        let text = render_screen(&state, 80, 24);
        assert!(text.contains("No snapshots in this index"));
        assert!(text.contains("Configure Snapper or Timeshift"));
    }

    #[test]
    fn timeline_fits_minimum_size_and_wide_layout() {
        let state = timeline_state(fixture());
        let min = render_screen(&state, MIN_WIDTH, MIN_HEIGHT);
        assert!(min.contains("Timeline"));
        assert!(min.contains("Focused snapshot"));
        let wide = render_screen(&state, 150, 45);
        assert!(wide.contains("Focused snapshot"));
        assert!(wide.contains("snapper/root"));
    }
}
