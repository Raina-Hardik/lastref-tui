//! Suggestions view: target input and optimizer results.

use std::collections::BTreeSet;

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph, Wrap};

use crate::app::{LoadedState, SuggestionOutcome};
use crate::format::{format_bytes, sanitize_text};
use crate::model_view::LogicalSnapshot;

pub fn render(frame: &mut Frame, area: Rect, loaded: &LoadedState) {
    let index = &loaded.index;
    let suggestions = &loaded.suggestions;
    let mut lines: Vec<Line> = Vec::new();

    lines.push(Line::from(Span::styled(
        "Suggestions: fewest snapshots to free a target",
        Style::new().add_modifier(Modifier::BOLD),
    )));
    lines.push(Line::raw(""));
    lines.push(Line::from("Target to free:"));
    lines.push(Line::from(Span::styled(
        format!("> {}_", sanitize_text(&suggestions.input)),
        Style::new().add_modifier(Modifier::REVERSED | Modifier::BOLD),
    )));
    lines.push(Line::from(
        "Units are binary: B, K/KiB, M/MiB, G/GiB, T/TiB (1 KiB = 1024 B).",
    ));
    if let Some(error) = &suggestions.parse_error {
        lines.push(Line::from(Span::styled(
            format!("! {}", sanitize_text(error)),
            Style::new().add_modifier(Modifier::BOLD),
        )));
    }
    lines.push(Line::raw(""));

    let max_freeable = index.freed_bytes(index.snapshot_root_ids());
    lines.push(Line::from(format!(
        "Max freeable by deleting all snapshots: {}",
        format_bytes(max_freeable)
    )));
    lines.push(Line::raw(""));

    match &suggestions.outcome {
        None => {
            lines.push(Line::from(
                "Enter a target and press Enter to run the optimizer.",
            ));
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
            let exact_label = if suggestion.exact {
                "exact"
            } else {
                "approximate — search budget exhausted"
            };
            lines.push(Line::from(Span::styled(
                format!(
                    "Suggestion: {} root id(s) in {} logical snapshot(s), frees {} — {}",
                    suggestion.snapshot_root_ids.len(),
                    logical.len(),
                    format_bytes(suggestion.freed_bytes),
                    exact_label,
                ),
                Style::new().add_modifier(Modifier::BOLD),
            )));
            for item in logical {
                let selected_count = item
                    .roots
                    .iter()
                    .filter(|root| suggested.contains(&root.root_id))
                    .count();
                let note = if selected_count < item.roots.len() {
                    format!(
                        " (partial: {} of {} roots)",
                        selected_count,
                        item.roots.len()
                    )
                } else if item.roots.len() > 1 {
                    format!(" ({} roots)", item.roots.len())
                } else {
                    String::new()
                };
                lines.push(Line::from(format!(
                    "  - {} [{}]{}",
                    sanitize_text(&item.display_name),
                    sanitize_text(&item.manager_label()),
                    note
                )));
            }
            lines.push(Line::from(
                "Press y to apply this selection to the timeline.",
            ));
        }
        Some(SuggestionOutcome::Unreachable { max_freeable_bytes }) => {
            lines.push(Line::from(Span::styled(
                format!(
                    "Target is unreachable: deleting all snapshots frees at most {}.",
                    format_bytes(*max_freeable_bytes)
                ),
                Style::new().add_modifier(Modifier::BOLD),
            )));
            lines.push(Line::from(
                "Press t to set the target to the maximum freeable size.",
            ));
        }
    }

    let block = Block::bordered().title(" Suggestions ");
    let inner = block.inner(area);
    frame.render_widget(block, area);
    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), inner);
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
        assert!(text.contains("Suggestions: fewest snapshots to free a target"));
        assert!(text.contains("Target to free:"));
        assert!(text.contains("Units are binary"));
        assert!(text.contains("Max freeable by deleting all snapshots: 6.0 KiB"));
        assert!(text.contains("press Enter to run"));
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
        assert!(text.contains("— exact"));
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
    fn suggestions_fit_minimum_size() {
        let state = suggestions_state("10 GiB", None);
        let text = render_screen(&state, MIN_WIDTH, MIN_HEIGHT);
        assert!(text.contains("Target to free:"));
        assert!(text.contains("Max freeable"));
    }
}
