//! Opening view: "Why is this disk full?".

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph, Wrap};

use crate::app::LoadedState;
use crate::format::{format_bytes, format_percent};
use crate::model_view::opening_buckets;

pub fn render(frame: &mut Frame, area: Rect, loaded: &LoadedState) {
    let index = &loaded.index;
    let buckets = opening_buckets(index);
    let mut lines: Vec<Line> = Vec::new();

    if index.filesystem.stale {
        lines.push(Line::from(Span::styled(
            "STALE: the filesystem changed during the scan; figures are a point-in-time snapshot and may be inconsistent. Rescan for reliable results.",
            Style::new().add_modifier(Modifier::REVERSED | Modifier::BOLD),
        )));
    }

    lines.push(Line::from(Span::styled(
        "Why is this disk full?",
        Style::new().add_modifier(Modifier::BOLD),
    )));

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

    let bar = proportion_bar(
        [
            buckets.live_bytes,
            buckets.one_snapshot_bytes,
            buckets.shared_snapshot_bytes,
            buckets.unexplained_data_bytes,
        ],
        denominator,
        42,
    );
    lines.push(Line::from(vec![
        Span::raw("Data bar  "),
        Span::styled(bar, Style::new().add_modifier(Modifier::BOLD)),
    ]));

    let rows = [
        ("█", "Live data (held by live roots)", buckets.live_bytes),
        ("▓", "One snapshot", buckets.one_snapshot_bytes),
        ("▒", "Shared snapshots", buckets.shared_snapshot_bytes),
        ("░", "Unexplained", buckets.unexplained_data_bytes),
    ];
    for (symbol, label, bytes) in rows {
        let percent = format_percent(bytes, denominator);
        lines.push(Line::from(format!(
            "  {symbol} {label:<32} {:>12}  {:>6}",
            format_bytes(bytes),
            percent
        )));
    }

    lines.push(Line::from(format!(
        "Data used: {}   (accounted in groups: {})",
        format_bytes(buckets.data_used_bytes),
        format_bytes(buckets.accounted_data_bytes),
    )));
    if !buckets.consistent {
        lines.push(Line::from(Span::styled(
            format!(
                "Warning: buckets sum to {} but data used is {} (stale or inconsistent index).",
                format_bytes(buckets.bucket_sum),
                format_bytes(buckets.data_used_bytes),
            ),
            Style::new().add_modifier(Modifier::BOLD),
        )));
    }
    lines.push(Line::from(format!(
        "Metadata used: {}   System used: {}   (not part of the data bar)",
        format_bytes(buckets.metadata_used_bytes),
        format_bytes(buckets.system_used_bytes),
    )));
    lines.push(Line::from(format!(
        "Selecting snapshots can free only one-snapshot and shared-snapshot data (up to {}).",
        format_bytes(
            buckets
                .one_snapshot_bytes
                .saturating_add(buckets.shared_snapshot_bytes)
        )
    )));

    if index.snapshots.is_empty() {
        lines.push(Line::from(
            "No snapshots found. Configure Snapper or Timeshift and rescan.",
        ));
    }

    let block = Block::bordered().title(" Opening view ");
    let inner = block.inner(area);
    frame.render_widget(block, area);
    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), inner);
}

fn proportion_bar(values: [u64; 4], total: u64, width: usize) -> String {
    if total == 0 {
        return "(no data)".to_string();
    }
    let symbols = ['█', '▓', '▒', '░'];
    let total_units = total as u128;
    let mut counts = [0usize; 4];
    let mut remainders: Vec<(usize, u128)> = Vec::with_capacity(4);
    let mut assigned = 0usize;

    for (index, value) in values.iter().enumerate() {
        let exact = (*value as u128) * (width as u128);
        let base = (exact / total_units) as usize;
        counts[index] = base;
        assigned += base;
        remainders.push((index, exact % total_units));
    }
    remainders.sort_by(|left, right| right.1.cmp(&left.1).then(left.0.cmp(&right.0)));
    let mut remaining = width.saturating_sub(assigned);
    for (index, _) in remainders {
        if remaining == 0 {
            break;
        }
        counts[index] += 1;
        remaining -= 1;
    }

    let mut bar = String::new();
    for (symbol, count) in symbols.iter().zip(counts) {
        for _ in 0..count {
            bar.push(*symbol);
        }
    }
    bar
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
        assert!(text.contains("Live data (held by live roots)"));
        assert!(text.contains("6.0 KiB"));
        assert!(text.contains("37.5%"));
        assert!(text.contains("One snapshot"));
        assert!(text.contains("2.0 KiB"));
        assert!(text.contains("12.5%"));
        assert!(text.contains("Shared snapshots"));
        assert!(text.contains("4.0 KiB"));
        assert!(text.contains("25.0%"));
        assert!(text.contains("Unexplained"));
        assert!(text.contains("Data used: 16.0 KiB"));
        assert!(text.contains("Metadata used: 8.0 KiB"));
        assert!(text.contains("System used: 64 B"));
        assert!(text.contains("Selecting snapshots can free only"));
    }

    #[test]
    fn opening_view_shows_metadata_and_warnings_at_minimum_size() {
        let mut index = fixture();
        index.filesystem.stale = true;
        index.totals.data_used_bytes = index.totals.data_used_bytes.saturating_add(4096);
        let text = render_screen(&state_with(index), MIN_WIDTH, MIN_HEIGHT);
        assert!(text.contains("STALE:"));
        assert!(text.contains("Warning: buckets sum to"));
        assert!(text.contains("Metadata used: 8.0 KiB"));
        assert!(text.contains("System used: 64 B"));
    }

    #[test]
    fn opening_view_fits_minimum_size() {
        let text = render_screen(&state_with(fixture()), MIN_WIDTH, MIN_HEIGHT);
        assert!(text.contains("Why is this disk full?"));
    }

    #[test]
    fn stale_opening_view_shows_banner() {
        let mut index = fixture();
        index.filesystem.stale = true;
        let text = render_screen(&state_with(index), 80, 24);
        assert!(text.contains("STALE:"));
        assert!(text.contains("Rescan"));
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
        assert!(text.contains("(no data)"));
    }
}
