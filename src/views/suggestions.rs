//! Suggestions view: centered target card with live optimizer results.

use std::collections::BTreeSet;

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use crate::app::{LoadedState, SuggestionOutcome};
use crate::format::{format_bytes, sanitize_text};
use crate::model_view::LogicalSnapshot;
use crate::views::{centered_rect, theme};

pub fn render(frame: &mut Frame, area: Rect, loaded: &LoadedState) {
    let index = &loaded.index;
    let suggestions = &loaded.suggestions;
    let width = area.width.saturating_sub(4).clamp(64, 84).min(area.width);
    let content_width = width.saturating_sub(2) as usize;

    let mut lines: Vec<Line> = Vec::new();
    lines.push(Line::from(Span::styled(
        "Target to free:",
        Style::new().add_modifier(Modifier::BOLD),
    )));
    lines.push(Line::from(Span::styled(
        format!("  > {}_", sanitize_text(&suggestions.input)),
        theme::selected_row(),
    )));
    lines.push(Line::from(Span::styled(
        "Units are binary: B, K/KiB, M/MiB, G/GiB, T/TiB (1 KiB = 1024 B).",
        theme::muted(),
    )));
    if let Some(error) = &suggestions.parse_error {
        lines.push(Line::from(Span::styled(
            format!("! {}", sanitize_text(error)),
            theme::error(),
        )));
    }
    lines.push(Line::raw(""));
    let max_freeable = index.freed_bytes(index.snapshot_root_ids());
    lines.push(Line::from(vec![
        Span::styled("Max freeable  ", theme::muted()),
        Span::styled(format_bytes(max_freeable), theme::warn()),
    ]));
    lines.push(Line::from(Span::styled(
        "─".repeat(content_width),
        theme::inactive_border(),
    )));

    match &suggestions.outcome {
        None => {
            let message = if suggestions.input.trim().is_empty() {
                "Type a target to see the fewest snapshots to free."
            } else {
                "Keep typing a target (for example '10 GiB')…"
            };
            lines.push(Line::from(Span::styled(message, theme::muted())));
        }
        Some(SuggestionOutcome::Success(suggestion)) => {
            let suggested: BTreeSet<u64> = suggestion.snapshot_root_ids.iter().copied().collect();
            let logical: Vec<&LogicalSnapshot> = loaded
                .timeline
                .items
                .iter()
                .filter(|item| {
                    item.roots
                        .iter()
                        .any(|root| suggested.contains(&root.root_id))
                })
                .collect();
            let exact_style = if suggestion.exact {
                theme::success()
            } else {
                theme::warn()
            };
            let base_spans = vec![
                Span::styled(" Frees ", theme::muted()),
                Span::styled(format_bytes(suggestion.freed_bytes), theme::success()),
                Span::styled(
                    format!(
                        "  ·  {} root(s)  ·  {} logical snapshot(s)  ",
                        suggestion.snapshot_root_ids.len(),
                        logical.len()
                    ),
                    theme::muted(),
                ),
            ];
            if suggestion.exact {
                let mut spans = base_spans;
                spans.push(Span::styled(" — exact ", exact_style));
                lines.push(Line::from(spans));
            } else {
                lines.push(Line::from(base_spans));
                lines.push(Line::from(Span::styled(
                    " — approximate — search budget exhausted ",
                    exact_style,
                )));
            }
            lines.push(Line::raw(""));
            for item in logical {
                let selected_count = item
                    .roots
                    .iter()
                    .filter(|root| suggested.contains(&root.root_id))
                    .count();
                let note = if selected_count < item.roots.len() {
                    format!(
                        "  (partial: {} of {} roots)",
                        selected_count,
                        item.roots.len()
                    )
                } else if item.roots.len() > 1 {
                    format!("  ({} roots)", item.roots.len())
                } else {
                    String::new()
                };
                lines.push(Line::from(vec![
                    Span::styled("  ● ", theme::accent()),
                    Span::styled(
                        sanitize_text(&item.display_name),
                        Style::new().add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(
                        format!("  [{}]", sanitize_text(&item.manager_label())),
                        theme::muted(),
                    ),
                    Span::raw(note),
                ]));
            }
            lines.push(Line::raw(""));
            lines.push(Line::from(Span::styled(
                "Press y to apply this selection to the timeline.",
                theme::accent(),
            )));
        }
        Some(SuggestionOutcome::Unreachable { max_freeable_bytes }) => {
            lines.push(Line::from(Span::styled(
                format!(
                    "Target is unreachable: deleting all snapshots frees at most {}.",
                    format_bytes(*max_freeable_bytes)
                ),
                theme::warn(),
            )));
            lines.push(Line::raw(""));
            lines.push(Line::from(
                "Press t to set the target to the maximum freeable size and rerun.",
            ));
        }
    }

    let height = (lines.len() as u16 + 2).clamp(8, area.height.min(24));
    let popup = centered_rect(width, height, area);
    let block = theme::panel(
        Line::from(vec![
            Span::styled(" Suggestions ", theme::accent()),
            Span::styled("fewest snapshots to free a target ", theme::muted()),
        ]),
        true,
    );
    let inner = block.inner(popup);
    frame.render_widget(block, popup);
    frame.render_widget(Paragraph::new(lines), inner);
}

#[cfg(test)]
mod tests {
    use crate::app::{AppState, SuggestionOutcome, View};
    use crate::source::IndexSource;
    use crate::views::{MIN_HEIGHT, MIN_WIDTH, render_screen};
    use lastref_core::optimize::SelectionSuggestion;

    const V2_FIXTURE: &str = include_str!("../../tests/fixtures/snapper-v2.jsonl");

    fn suggestions_state(input: &str, outcome: Option<SuggestionOutcome>) -> AppState {
        let index = lastref_core::read_index_str(V2_FIXTURE).unwrap();
        let mut state = AppState::loaded(IndexSource::Stdin, index, Vec::new(), None);
        let loaded = state.loaded.as_mut().unwrap();
        loaded.view = View::Suggestions;
        loaded.suggestions.input = input.to_string();
        loaded.suggestions.outcome = outcome;
        state
    }

    fn press(state: &mut AppState, c: char) {
        state.handle_key(crossterm::event::KeyEvent::new(
            crossterm::event::KeyCode::Char(c),
            crossterm::event::KeyModifiers::NONE,
        ));
    }

    #[test]
    fn suggestions_empty_state_and_max_freeable() {
        let state = suggestions_state("", None);
        let text = render_screen(&state, 80, 24);
        assert!(text.contains("Suggestions"));
        assert!(text.contains("Target to free:"));
        assert!(text.contains("Units are binary"));
        assert!(text.contains("Max freeable"));
        assert!(text.contains("6.0 KiB"));
        assert!(text.contains("Type a target"));
    }

    #[test]
    fn suggestions_success_exact_and_apply_hint() {
        let mut state = suggestions_state("", None);
        for c in "4096".chars() {
            press(&mut state, c);
        }
        state.handle_key(crossterm::event::KeyEvent::new(
            crossterm::event::KeyCode::Enter,
            crossterm::event::KeyModifiers::NONE,
        ));
        let text = render_screen(&state, 80, 24);
        assert!(text.contains("— exact"), "{text}");
        assert!(text.contains("Press y to apply"));
        assert!(text.contains("snapper/root"));
    }

    #[test]
    fn suggestions_approximate_badge() {
        let outcome = SuggestionOutcome::Success(SelectionSuggestion {
            snapshot_root_ids: vec![257, 258],
            freed_bytes: 6144,
            exact: false,
        });
        let state = suggestions_state("6 KiB", Some(outcome));
        let text = render_screen(&state, 120, 30);
        assert!(text.contains("approximate — search budget exhausted"));
        assert!(text.contains("2 logical snapshot(s)"));
    }

    #[test]
    fn suggestions_unreachable_state() {
        let outcome = SuggestionOutcome::Unreachable {
            max_freeable_bytes: 6144,
        };
        let state = suggestions_state("1 TiB", Some(outcome));
        let text = render_screen(&state, 80, 24);
        assert!(text.contains("Target is unreachable"));
        assert!(text.contains("6.0 KiB"));
        assert!(text.contains("Press t to set the target"));
    }

    #[test]
    fn suggestions_parse_error_is_shown() {
        let mut state = suggestions_state("", None);
        for c in "5 GB".chars() {
            press(&mut state, c);
        }
        state.handle_key(crossterm::event::KeyEvent::new(
            crossterm::event::KeyCode::Enter,
            crossterm::event::KeyModifiers::NONE,
        ));
        let text = render_screen(&state, 80, 24);
        assert!(text.contains("!"));
        assert!(text.contains("ambiguous"));
    }

    #[test]
    fn suggestions_fit_minimum_size_and_center_on_wide() {
        let state = suggestions_state("10 GiB", None);
        let min = render_screen(&state, MIN_WIDTH, MIN_HEIGHT);
        assert!(min.contains("Target to free:"));
        assert!(min.contains("Max freeable"));
        let wide = render_screen(&state, 150, 45);
        assert!(wide.contains("Target to free:"));
    }
}
