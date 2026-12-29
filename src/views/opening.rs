//! Opening view: treemap of disk usage buckets + summary panel.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use crate::app::LoadedState;
use crate::format::{format_bytes, format_percent};
use crate::model_view::{OpeningBuckets, opening_buckets};
use crate::views::theme;
use crate::views::treemap::{Treemap, TreemapItem};

pub fn render(frame: &mut Frame, area: Rect, loaded: &LoadedState) {
    let index = &loaded.index;
    let buckets = opening_buckets(index);
    let [left, right] =
        Layout::horizontal([Constraint::Percentage(56), Constraint::Percentage(44)])
            .spacing(1)
            .areas(area);
    render_treemap(frame, left, &buckets);
    render_summary(
        frame,
        right,
        &buckets,
        index.snapshots.is_empty(),
        index.filesystem.stale,
    );
}

fn render_treemap(frame: &mut Frame, area: Rect, buckets: &OpeningBuckets) {
    let block = theme::panel(theme::panel_title("Disk usage", true), true);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let items = [
        TreemapItem {
            label: "Live".to_string(),
            bytes: buckets.live_bytes,
            color: Color::LightGreen,
        },
        TreemapItem {
            label: "One".to_string(),
            bytes: buckets.one_snapshot_bytes,
            color: Color::LightBlue,
        },
        TreemapItem {
            label: "Shared".to_string(),
            bytes: buckets.shared_snapshot_bytes,
            color: Color::LightYellow,
        },
        TreemapItem {
            label: "Unexpl.".to_string(),
            bytes: buckets.unexplained_data_bytes,
            color: Color::LightMagenta,
        },
    ];
    let total = if buckets.bucket_sum > 0 {
        buckets.bucket_sum
    } else {
        buckets.data_used_bytes
    };
    if total == 0 {
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(
                "No data to visualize",
                theme::muted(),
            )))
            .centered(),
            inner,
        );
        return;
    }
    frame.render_widget(
        Treemap {
            items: &items,
            total,
        },
        inner,
    );
}

fn render_summary(
    frame: &mut Frame,
    area: Rect,
    buckets: &OpeningBuckets,
    no_snapshots: bool,
    stale: bool,
) {
    let block = theme::panel(theme::panel_title("Why is this disk full?", true), true);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let width = inner.width as usize;
    let use_color = theme::colors_enabled();

    let denominator = if buckets.consistent {
        if buckets.data_used_bytes > 0 {
            buckets.data_used_bytes
        } else {
            buckets.bucket_sum
        }
    } else if buckets.bucket_sum > 0 {
        buckets.bucket_sum
    } else {
        0
    };

    let mut lines = vec![
        Line::from(vec![
            Span::styled("Data used  ", theme::muted()),
            Span::styled(
                format_bytes(buckets.data_used_bytes),
                Style::new().add_modifier(ratatui::style::Modifier::BOLD),
            ),
        ]),
        Line::from(vec![
            Span::styled("Freeable  ", theme::muted()),
            Span::styled(
                format_bytes(
                    buckets
                        .one_snapshot_bytes
                        .saturating_add(buckets.shared_snapshot_bytes),
                ),
                theme::success(),
            ),
        ]),
        Line::from(Span::styled("─".repeat(width), theme::inactive_border())),
    ];

    let legend = [
        ('█', Color::LightGreen, "Live data", buckets.live_bytes),
        (
            '▓',
            Color::LightBlue,
            "One snapshot",
            buckets.one_snapshot_bytes,
        ),
        (
            '▒',
            Color::LightYellow,
            "Shared",
            buckets.shared_snapshot_bytes,
        ),
        (
            '░',
            Color::LightMagenta,
            "Unexplained",
            buckets.unexplained_data_bytes,
        ),
    ];
    for (symbol, color, label, bytes) in legend {
        let symbol_style = if use_color {
            Style::new().fg(color)
        } else {
            Style::new().add_modifier(ratatui::style::Modifier::BOLD)
        };
        let percent = format_percent(bytes, denominator);
        let row = Line::from(vec![
            Span::styled(format!("{symbol} "), symbol_style),
            Span::raw(format!("{label:<12}")),
            Span::styled(
                format!("{:>10}", format_bytes(bytes)),
                Style::new().add_modifier(ratatui::style::Modifier::BOLD),
            ),
            Span::raw(" "),
            Span::styled(percent, theme::muted()),
        ]);
        lines.push(row);
    }

    lines.push(Line::from(Span::styled(
        "─".repeat(width),
        theme::inactive_border(),
    )));
    lines.push(Line::from(format!(
        "Metadata used: {}",
        format_bytes(buckets.metadata_used_bytes)
    )));
    lines.push(Line::from(format!(
        "System used: {}",
        format_bytes(buckets.system_used_bytes)
    )));

    if buckets.consistent && no_snapshots {
        lines.push(Line::from(
            "No snapshots found. Configure Snapper or Timeshift and rescan.",
        ));
    } else {
        lines.push(Line::from(Span::styled(
            "Snapshots can free only one-snapshot + shared data.",
            theme::muted(),
        )));
    }

    if !buckets.consistent {
        lines.push(Line::from(Span::styled(
            format!(
                "Warning: buckets sum to {} but data used is {}.",
                format_bytes(buckets.bucket_sum),
                format_bytes(buckets.data_used_bytes)
            ),
            theme::warn(),
        )));
        lines.push(Line::from(Span::styled(
            "Warning: inconsistent index totals (stale scan?); rescan for reliable results.",
            theme::warn(),
        )));
    } else if stale {
        lines.push(Line::from(Span::styled(
            "STALE: filesystem changed during scan; rescan for reliable results.",
            theme::warn(),
        )));
    }

    let paragraph = Paragraph::new(lines).wrap(ratatui::widgets::Wrap { trim: false });
    frame.render_widget(paragraph, inner);
}

#[cfg(test)]
mod tests {
    use crate::app::{AppState, View};
    use crate::source::IndexSource;
    use crate::views::{MIN_HEIGHT, MIN_WIDTH, render_screen};
    use lastref_core::{Index, Totals};

    const V2_FIXTURE: &str = include_str!("../../tests/fixtures/snapper-v2.jsonl");

    fn fixture() -> Index {
        lastref_core::read_index_str(V2_FIXTURE).unwrap()
    }

    fn state_with(index: Index) -> AppState {
        let mut state = AppState::loaded(IndexSource::Stdin, index, Vec::new(), None);
        state.loaded.as_mut().unwrap().view = View::Opening;
        state
    }

    #[test]
    fn opening_view_shows_buckets_and_percentages() {
        let text = render_screen(&state_with(fixture()), 80, 24);
        assert!(text.contains("Why is this disk full?"));
        assert!(text.contains("Live data"));
        assert!(text.contains("6.0 KiB"));
        assert!(text.contains("37.5%"));
        assert!(text.contains("One snapshot"));
        assert!(text.contains("2.0 KiB"));
        assert!(text.contains("12.5%"));
        assert!(text.contains("Shared"));
        assert!(text.contains("4.0 KiB"));
        assert!(text.contains("25.0%"));
        assert!(text.contains("Unexplained"));
        assert!(text.contains("Data used  16.0 KiB"));
        assert!(text.contains("Metadata used: 8.0 KiB"));
        assert!(text.contains("System used: 64 B"));
        assert!(text.contains("Disk usage"));
    }

    #[test]
    fn opening_view_shows_metadata_and_warnings_at_minimum_size() {
        let mut index = fixture();
        index.filesystem.stale = true;
        index.totals.data_used_bytes = index.totals.data_used_bytes.saturating_add(4096);
        let text = render_screen(&state_with(index), MIN_WIDTH, MIN_HEIGHT);
        assert!(text.contains("Warning: buckets sum to"));
        assert!(text.contains("Metadata used: 8.0 KiB"));
        assert!(text.contains("System used: 64 B"));
    }

    #[test]
    fn opening_view_fits_minimum_size() {
        let text = render_screen(&state_with(fixture()), MIN_WIDTH, MIN_HEIGHT);
        assert!(text.contains("Why is this disk full?"));
        assert!(text.contains("Disk usage"));
    }

    #[test]
    fn stale_opening_view_shows_banner() {
        let mut index = fixture();
        index.filesystem.stale = true;
        let text = render_screen(&state_with(index), 120, 40);
        assert!(text.contains("STALE"));
        assert!(text.contains("rescan"));
    }

    #[test]
    fn inconsistent_totals_are_surfaced() {
        let mut index = fixture();
        index.totals.data_used_bytes = index.totals.data_used_bytes.saturating_add(4096);
        let text = render_screen(&state_with(index), 120, 40);
        assert!(text.contains("Warning: buckets sum to"));
        assert!(text.contains("inconsistent index"));
    }

    #[test]
    fn empty_index_shows_empty_state() {
        let mut index = fixture();
        index.snapshots.clear();
        index.live_roots.clear();
        index.groups.clear();
        index.metadata_groups.clear();
        index.files.clear();
        index.totals = Totals::default();
        let text = render_screen(&state_with(index), 80, 24);
        assert!(text.contains("No snapshots found"));
        assert!(text.contains("No data to visualize"));
    }

    #[test]
    fn wide_and_tall_layouts_reflow() {
        let narrow = render_screen(&state_with(fixture()), 80, 24);
        let wide = render_screen(&state_with(fixture()), 150, 45);
        assert!(narrow.contains("Disk usage"));
        assert!(wide.contains("Disk usage"));
        assert!(wide.contains("Why is this disk full?"));
    }
}
