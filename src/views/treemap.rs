//! Small slice-and-dice treemap widget for the opening view.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Paragraph, Widget};

use crate::format::{format_bytes, format_percent};
use crate::views::theme::colors_enabled;
use crate::views::truncate_width;

/// One weighted block in the treemap.
#[derive(Debug, Clone)]
pub(crate) struct TreemapItem {
    pub label: String,
    pub bytes: u64,
    pub color: Color,
}

/// A responsive treemap of buckets.
pub(crate) struct Treemap<'a> {
    pub items: &'a [TreemapItem],
    pub total: u64,
    pub focus: Option<usize>,
}

/// Lay `weights` out into non-overlapping rectangles covering `area`.
pub(crate) fn layout_treemap(area: Rect, weights: &[u64]) -> Vec<Rect> {
    let mut result = vec![Rect::default(); weights.len()];
    let active: Vec<(usize, u64)> = weights
        .iter()
        .enumerate()
        .filter(|(_, weight)| **weight > 0)
        .map(|(index, weight)| (index, *weight))
        .collect();
    let split_columns = area.width >= area.height;
    layout_group(area, &active, &mut result, split_columns);
    result
}

fn layout_group(area: Rect, items: &[(usize, u64)], out: &mut [Rect], split_columns: bool) {
    if items.is_empty() || area.width == 0 || area.height == 0 {
        return;
    }
    if items.len() == 1 {
        out[items[0].0] = area;
        return;
    }
    let total: u128 = items.iter().map(|(_, weight)| *weight as u128).sum();
    if total == 0 {
        return;
    }

    let mut best_split = items.len() / 2;
    let mut best_diff = u128::MAX;
    let mut prefix = 0u128;
    for split in 1..items.len() {
        prefix += items[split - 1].1 as u128;
        let diff = prefix.abs_diff(total - prefix);
        if diff < best_diff {
            best_diff = diff;
            best_split = split;
        }
    }
    let first_weight: u128 = items[..best_split]
        .iter()
        .map(|(_, weight)| *weight as u128)
        .sum();

    if split_columns {
        let width = area.width as u128;
        let mut first_width = ((width * first_weight + total / 2) / total) as u16;
        if area.width >= 2 {
            first_width = first_width.clamp(1, area.width - 1);
        }
        let first = Rect {
            x: area.x,
            y: area.y,
            width: first_width,
            height: area.height,
        };
        let second = Rect {
            x: area.x + first_width,
            y: area.y,
            width: area.width - first_width,
            height: area.height,
        };
        layout_group(first, &items[..best_split], out, false);
        layout_group(second, &items[best_split..], out, false);
    } else {
        let height = area.height as u128;
        let mut first_height = ((height * first_weight + total / 2) / total) as u16;
        if area.height >= 2 {
            first_height = first_height.clamp(1, area.height - 1);
        }
        let first = Rect {
            x: area.x,
            y: area.y,
            width: area.width,
            height: first_height,
        };
        let second = Rect {
            x: area.x,
            y: area.y + first_height,
            width: area.width,
            height: area.height - first_height,
        };
        layout_group(first, &items[..best_split], out, true);
        layout_group(second, &items[best_split..], out, true);
    }
}

impl Widget for Treemap<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if area.width == 0 || area.height == 0 {
            return;
        }
        let weights: Vec<u64> = self.items.iter().map(|item| item.bytes).collect();
        let rects = layout_treemap(area, &weights);
        let use_color = colors_enabled();

        for (index, (item, rect)) in self.items.iter().zip(rects).enumerate() {
            if rect.width == 0 || rect.height == 0 {
                continue;
            }
            let focused = self.focus == Some(index);
            let label_style = if use_color {
                Style::new()
                    .fg(Color::Black)
                    .bg(item.color)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::new().add_modifier(Modifier::BOLD)
            };
            if use_color {
                buf.set_style(rect, Style::new().bg(item.color));
            }
            let padded = Rect {
                x: rect.x.saturating_add(1),
                y: rect.y.saturating_add(1),
                width: rect.width.saturating_sub(2),
                height: rect.height.saturating_sub(2),
            };
            let text_area = if padded.width >= 4 && padded.height >= 1 {
                padded
            } else {
                rect
            };
            if text_area.width > 0 && text_area.height > 0 {
                let width = text_area.width as usize;
                let label = if focused {
                    format!("▸ {}", item.label)
                } else {
                    item.label.clone()
                };
                let mut lines = vec![Line::from(Span::styled(
                    truncate_width(&label, width),
                    label_style,
                ))];
                if text_area.height >= 2 && width >= 5 {
                    let amount = format!(
                        "{}  {}",
                        format_bytes(item.bytes),
                        format_percent(item.bytes, self.total)
                    );
                    lines.push(Line::from(Span::styled(
                        truncate_width(&amount, width),
                        label_style,
                    )));
                }
                Paragraph::new(lines)
                    .style(label_style)
                    .render(text_area, buf);
            }
            if focused && rect.width >= 4 && rect.height >= 3 {
                let border_style = if use_color {
                    Style::new().fg(Color::Black).add_modifier(Modifier::BOLD)
                } else {
                    Style::new().add_modifier(Modifier::BOLD)
                };
                Block::bordered()
                    .border_type(BorderType::Double)
                    .border_style(border_style)
                    .render(rect, buf);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_covers_area_without_overlap() {
        let area = Rect::new(0, 0, 60, 20);
        let weights = [6144, 2048, 4096, 4096];
        let rects = layout_treemap(area, &weights);
        assert_eq!(rects.len(), 4);
        let mut total_area = 0u32;
        for (index, rect) in rects.iter().enumerate() {
            assert!(rect.width > 0 && rect.height > 0, "rect {index} empty");
            assert!(rect.x >= area.x && rect.y >= area.y);
            assert!(rect.x + rect.width <= area.x + area.width);
            assert!(rect.y + rect.height <= area.y + area.height);
            total_area += u32::from(rect.width) * u32::from(rect.height);
            for other in &rects[index + 1..] {
                let overlap_x = rect.x < other.x + other.width && other.x < rect.x + rect.width;
                let overlap_y = rect.y < other.y + other.height && other.y < rect.y + rect.height;
                assert!(!(overlap_x && overlap_y), "rects overlap");
            }
        }
        assert_eq!(total_area, u32::from(area.width) * u32::from(area.height));
    }

    #[test]
    fn layout_ignores_zero_weights() {
        let area = Rect::new(0, 0, 40, 10);
        let rects = layout_treemap(area, &[100, 0, 100]);
        assert!(rects[1].width == 0 && rects[1].height == 0);
        assert!(rects[0].width > 0 && rects[2].width > 0);
        for rect in [rects[0], rects[2]] {
            assert!(rect.x >= area.x && rect.x + rect.width <= area.x + area.width);
        }
    }
}
