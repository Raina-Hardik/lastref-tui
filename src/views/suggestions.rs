//! Suggestions view: simple full-panel target form with live results.

use std::collections::BTreeSet;

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use crate::app::{LoadedState, SuggestionOutcome};
use crate::format::{format_bytes, sanitize_text};
use crate::model_view::LogicalSnapshot;
use crate::views::{centered_rect, pad_width, theme};

pub fn render(frame: &mut Frame, area: Rect, loaded: &LoadedState) {
    let index = &loaded.index;
    let suggestions = &loaded.suggestions;
    let block = theme::panel(
        Line::from(vec![
            Span::styled(" Free space ", theme::accent()),
            Span::styled(
                "choose a size, get the fewest snapshots to delete ",
                theme::muted(),
            ),
        ]),
        true,
    );
    let inner = crate::views::pad_x(block.inner(area));
    frame.render_widget(block, area);
    let content_width = inner.width.saturating_sub(4).clamp(40, 82);

    let mut lines: Vec<Line> = Vec::new();
    lines.push(Line::from(Span::styled(
        "How much space do you want to free?",
        Style::new().add_modifier(Modifier::BOLD),
    )));
    let input_text = pad_width(
        &format!("  > {}_", sanitize_text(&suggestions.input)),
        content_width as usize,
    );
    lines.push(Line::from(Span::styled(input_text, theme::selected_row())));
    lines.push(Line::from(Span::styled(
        "Examples: 500 MiB · 10 GiB · 2 TiB   (binary units: 1 GiB = 1024 MiB)",
        theme::muted(),
    )));
    if let Some(error) = &suggestions.parse_error {
        lines.push(Line::from(Span::styled(
            format!("! {}", sanitize_text(error)),
            theme::error(),
        )));
    }
    let max_freeable = index.freed_bytes(index.snapshot_root_ids());
    lines.push(Line::from(vec![
        Span::styled("Deleting all snapshots frees at most ", theme::muted()),
        Span::styled(format_bytes(max_freeable), theme::warn()),
        Span::styled(".", theme::muted()),
    ]));
    lines.push(Line::raw(""));

    match &suggestions.outcome {
        None => {
            let message = if suggestions.input.trim().is_empty() {
                "Type a target size above — we'll pick the fewest snapshots to delete to free at least that much."
            } else {
                "Keep typing a target size (for example 10 GiB)…"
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
            let snapshot_word = if logical.len() == 1 {
                "snapshot"
            } else {
                "snapshots"
            };
            lines.push(Line::from(vec![
                Span::styled("Delete ", theme::muted()),
                Span::styled(
                    format!("{} {snapshot_word}", logical.len()),
                    Style::new().add_modifier(Modifier::BOLD),
                ),
                Span::styled(" to free at least your target:", theme::muted()),
            ]));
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
            let freed_line = Line::from(vec![
                Span::styled("This frees ", theme::muted()),
                Span::styled(format_bytes(suggestion.freed_bytes), theme::success()),
                if suggestion.exact {
                    Span::styled(" — exact", exact_style)
                } else {
                    Span::styled(" — approximate", exact_style)
                },
            ]);
            lines.push(freed_line);
            if !suggestion.exact {
                lines.push(Line::from(Span::styled(
                    "Note: approximate — search budget exhausted",
                    theme::warn(),
                )));
            }
            lines.push(Line::raw(""));
            lines.push(Line::from(Span::styled(
                "Press y to apply: selects these snapshots on the Timeline (then d shows the delete command).",
                theme::accent(),
            )));
        }
        Some(SuggestionOutcome::Unreachable { max_freeable_bytes }) => {
            lines.push(Line::from(Span::styled(
                format!(
                    "Target is unreachable: deleting every snapshot would free only {}.",
                    format_bytes(*max_freeable_bytes)
                ),
                theme::warn(),
            )));
            lines.push(Line::raw(""));
            lines.push(Line::from(format!(
                "Press t to try the maximum ({}) instead.",
                format_bytes(*max_freeable_bytes)
            )));
        }
    }

    let content_height = (lines.len() as u16).min(inner.height);
    let content = centered_rect(content_width, content_height, inner);
    frame.render_widget(Paragraph::new(lines), content);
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
        assert!(text.contains("Free space"));
        assert!(text.contains("How much space do you want to free?"));
        assert!(text.contains("Examples: 500 MiB"));
        assert!(text.contains("Deleting all snapshots frees at most"));
        assert!(text.contains("6.0 KiB"));
        assert!(text.contains("Type a target"));
    }

    #[test]
    fn suggestions_success_exact_and_apply_hint() {
        let mut state = suggestions_state("", None);
        for c in "4096".chars() {
            press(&mut state, c);
        }
        let text = render_screen(&state, 80, 24);
        assert!(text.contains("Delete 2 snapshots to free at least your target:"));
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
        assert!(text.contains("Delete 2 snapshots"));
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
        assert!(text.contains("Press t to try the maximum"));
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
        assert!(min.contains("How much space do you want to free?"));
        assert!(min.contains("Deleting all snapshots frees at most"));
        let wide = render_screen(&state, 150, 45);
        assert!(wide.contains("How much space do you want to free?"));
    }
}
