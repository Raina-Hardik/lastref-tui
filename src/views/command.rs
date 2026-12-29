//! Read-only delete-command modal.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Clear, Paragraph, Wrap};

use crate::app::LoadedState;
use crate::format::sanitize_text;
use crate::views::{centered_rect, theme};

pub fn render(frame: &mut Frame, area: Rect, loaded: &LoadedState) {
    let commands = loaded.delete_commands();
    let mut lines: Vec<Line> = vec![
        Line::from(Span::styled(
            "Read-only suggestions: nothing is executed. Review before running; you are responsible for them.",
            theme::warn(),
        )),
        Line::raw(""),
    ];

    if !commands.snapper.is_empty() {
        lines.push(Line::from(Span::styled("Snapper", theme::accent())));
        for command in &commands.snapper {
            lines.push(command_line(command));
        }
        lines.push(Line::raw(""));
    }

    if !commands.timeshift.is_empty() {
        lines.push(Line::from(Span::styled("Timeshift", theme::accent())));
        for command in &commands.timeshift {
            lines.push(command_line(&command.command));
            lines.push(Line::from(Span::styled(
                format!(
                    "    # roots: {}",
                    sanitize_text(&command.root_paths.join(", "))
                ),
                theme::muted(),
            )));
        }
        lines.push(Line::from(Span::styled(
            "    # Warning: deleting subvolumes manually can leave Timeshift metadata inconsistent; prefer the timeshift command.",
            theme::warn(),
        )));
        lines.push(Line::raw(""));
    }

    if !commands.timeshift_partial.is_empty() {
        lines.push(Line::from(Span::styled(
            "Timeshift (partial selection)",
            theme::warn(),
        )));
        for name in &commands.timeshift_partial {
            lines.push(Line::from(format!(
                "  # {} partially selected; timeshift --delete removes all of its roots.",
                sanitize_text(name)
            )));
        }
        lines.push(Line::from(
            "    # Use the btrfs subvolume delete lines below to match the selection.",
        ));
        lines.push(Line::raw(""));
    }

    if !commands.subvolumes.is_empty() {
        lines.push(Line::from(Span::styled(
            "Manual subvolume fallback (matches selected roots)",
            theme::accent(),
        )));
        for command in &commands.subvolumes {
            lines.push(command_line(command));
        }
    }

    let width = area.width.saturating_sub(4).clamp(1, 96);
    let height = area.height.saturating_sub(4).clamp(1, 30);
    let popup = centered_rect(width, height, area);
    frame.render_widget(Clear, popup);
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(theme::warn())
        .title(Line::from(Span::styled(
            " Delete commands (read-only) · never executed ",
            theme::warn(),
        )))
        .title_bottom(theme::key_hints(
            &[
                ("Esc/d", "close"),
                ("jk", "scroll"),
                ("PgUp/PgDn", "scroll"),
            ],
            popup.width.saturating_sub(2) as usize,
        ));
    let inner = block.inner(popup);
    frame.render_widget(block, popup);
    let scroll = loaded
        .command_modal
        .as_ref()
        .map(|modal| modal.scroll)
        .unwrap_or(0);
    frame.render_widget(
        Paragraph::new(lines)
            .wrap(Wrap { trim: false })
            .scroll((scroll, 0)),
        inner,
    );
}

fn command_line(command: &str) -> Line<'static> {
    Line::from(vec![
        Span::styled("  $ ", theme::accent()),
        Span::styled(
            sanitize_text(command),
            Style::new().add_modifier(Modifier::BOLD),
        ),
    ])
}

#[cfg(test)]
mod tests {
    use crate::app::{AppState, CommandModal, View};
    use crate::source::IndexSource;
    use crate::views::{MIN_HEIGHT, MIN_WIDTH, render_screen};

    const V2_FIXTURE: &str = include_str!("../../tests/fixtures/snapper-v2.jsonl");

    fn modal_state() -> AppState {
        let index = lastref_core::read_index_str(V2_FIXTURE).unwrap();
        let mut state = AppState::loaded(IndexSource::Stdin, index, Vec::new(), None);
        {
            let loaded = state.loaded.as_mut().unwrap();
            loaded.view = View::Timeline;
            loaded.timeline.selection.insert(257);
            loaded.command_modal = Some(CommandModal::default());
        }
        state
    }

    #[test]
    fn modal_shows_read_only_warning_and_snapper_commands() {
        let state = modal_state();
        let text = render_screen(&state, 90, 30);
        assert!(text.contains("Delete commands (read-only)"));
        assert!(text.contains("nothing is executed"));
        assert!(text.contains("Snapper"));
        assert!(text.contains("sudo snapper -c root delete 1"));
        assert!(text.contains("sudo btrfs subvolume delete /.snapshots/1/snapshot"));
        assert!(text.contains("Esc/d close"));
    }

    #[test]
    fn modal_shows_timeshift_warning() {
        use lastref_core::{Filesystem, Index, Snapshot, Totals};

        let mut index = lastref_core::read_index_str(V2_FIXTURE).unwrap();
        index.snapshots.clear();
        index.snapshots.push(Snapshot {
            id: "t1".to_string(),
            root_id: 300,
            parent_root_id: None,
            source_root_id: None,
            parent_uuid: None,
            path: "/timeshift-btrfs/snapshots/2026-01-02_10-00-00/@".to_string(),
            manager: "timeshift".to_string(),
            config: None,
            display_name: "2026-01-02_10-00-00".to_string(),
            timestamp: Some("2026-01-02T10:00:00Z".to_string()),
            description: None,
        });
        index.snapshots.push(Snapshot {
            id: "t2".to_string(),
            root_id: 301,
            parent_root_id: None,
            source_root_id: None,
            parent_uuid: None,
            path: "/timeshift-btrfs/snapshots/2026-01-02_10-00-00/@home".to_string(),
            manager: "timeshift".to_string(),
            config: None,
            display_name: "2026-01-02_10-00-00".to_string(),
            timestamp: Some("2026-01-02T10:00:00Z".to_string()),
            description: None,
        });
        // Use a minimal index with the same filesystem UUID and no groups.
        let index = Index {
            scanned_at: index.scanned_at,
            filesystem: Filesystem {
                uuid: "11111111-2222-3333-4444-555555555555".to_string(),
                mountpoint: "/".to_string(),
                generation_start: 1,
                generation_end: 1,
                stale: false,
            },
            snapshots: index.snapshots,
            live_roots: Vec::new(),
            totals: Totals::default(),
            groups: Vec::new(),
            metadata_groups: Vec::new(),
            files: Vec::new(),
        };
        let mut state = AppState::loaded(IndexSource::Stdin, index, Vec::new(), None);
        {
            let loaded = state.loaded.as_mut().unwrap();
            loaded.view = View::Timeline;
            loaded.timeline.selection.insert(300);
            loaded.timeline.selection.insert(301);
            loaded.command_modal = Some(CommandModal::default());
        }
        let text = render_screen(&state, 100, 34);
        assert!(text.contains("Timeshift"));
        assert!(text.contains("sudo timeshift --delete --snapshot 2026-01-02_10-00-00"));
        assert!(text.contains("leave Timeshift metadata inconsistent"));
        assert!(text.contains("# roots:"));
    }

    #[test]
    fn modal_shows_partial_timeshift_warning() {
        let mut index = lastref_core::read_index_str(V2_FIXTURE).unwrap();
        index.snapshots.truncate(2);
        for snapshot in &mut index.snapshots {
            snapshot.manager = "timeshift".to_string();
            snapshot.config = None;
            snapshot.display_name = "2026-01-02_10-00-00".to_string();
            snapshot.timestamp = Some("2026-01-02T10:00:00Z".to_string());
        }
        let mut state = AppState::loaded(IndexSource::Stdin, index, Vec::new(), None);
        {
            let loaded = state.loaded.as_mut().unwrap();
            loaded.view = View::Timeline;
            loaded.timeline.selection.insert(257);
            loaded.command_modal = Some(CommandModal::default());
        }
        let text = render_screen(&state, 140, 40);
        assert!(text.contains("Timeshift (partial selection)"));
        assert!(text.contains("timeshift --delete removes all of its roots"));
    }

    #[test]
    fn modal_fits_minimum_size_and_scrolls() {
        let mut state = modal_state();
        let text = render_screen(&state, MIN_WIDTH, MIN_HEIGHT);
        assert!(text.contains("Delete commands"));
        state.loaded.as_mut().unwrap().command_modal = Some(CommandModal { scroll: 3 });
        let text = render_screen(&state, MIN_WIDTH, MIN_HEIGHT);
        assert!(text.contains("Delete commands"));
    }
}
