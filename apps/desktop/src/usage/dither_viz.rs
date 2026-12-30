//! Bayer 8×8 dithered data visualizations for the Usage dashboard and bar popover.
//! All canvases are pure paints with zero idle redraws and adapt to light and dark themes.
use std::{cell::Cell, rc::Rc};

use bruh_system::ccusage::{HeatmapCell, TimelineDay, format_tokens, format_usd};
use gpui::{prelude::*, *};

use crate::{look::Look, scenery::dither::bayer};

/// Distinct, theme-calibrated color for each `ccusage` agent.
pub fn agent_color(agent: &str, l: &Look) -> Hsla {
    let dark = l.paper.l < 0.5;
    let hex = match agent {
        "claude" => if dark { 0xe58665 } else { 0xd46a47 },
        "codex" => if dark { 0x8a90ff } else { 0x676df2 },
        "antigravity" | "gemini" => if dark { 0x5ca4ff } else { 0x2f81eb },
        "grok" => if dark { 0xf5a623 } else { 0xd97706 },
        "opencode" => if dark { 0x28c78d } else { 0x0e9f6e },
        "cursor" => if dark { 0x22d3ee } else { 0x0891b2 },
        "devin" => if dark { 0xf472b6 } else { 0xdb2777 },
        "copilot" => if dark { 0xa78bfa } else { 0x7c3aed },
        "cline" => if dark { 0xfbbf24 } else { 0xca8a04 },
        _ => {
            let hash = agent.bytes().fold(0usize, |acc, b| acc.wrapping_mul(31).wrapping_add(b as usize));
            return crate::scenery::dither::ink(hash % 24, dark);
        }
    };
    rgb(hex).into()
}

/// Colors for the 4 token composition categories: [cache_read, cache_create, input, output].
pub fn token_colors(l: &Look) -> [Hsla; 4] {
    let dark = l.paper.l < 0.5;
    if dark {
        [rgb(0x28c78d).into(), rgb(0x5ca4ff).into(), rgb(0xe58665).into(), rgb(0x9a9eff).into()]
    } else {
        [rgb(0x0e9f6e).into(), rgb(0x2f81eb).into(), rgb(0xd46a47).into(), rgb(0x676df2).into()]
    }
}

/// Subtle radial Bayer-dither corner accent for KPI hero cards.
pub fn corner_glow(color: Hsla, l: &Look) -> AnyElement {
    let dark = l.paper.l < 0.5;
    let alpha = if dark { 0.24 } else { 0.19 };
    let tint = color.opacity(alpha);
    canvas(|_, _, _| {}, move |b, _, window, _| {
        const CELL: f32 = 3.0;
        let cols = ((f32::from(b.size.width) / CELL) as usize).max(1);
        let rows = ((f32::from(b.size.height) / CELL) as usize).max(1);
        let dot = size(px(CELL - 0.8), px(CELL - 0.8));
        for row in 0..rows {
            let ny = row as f32 / rows as f32;
            for col in 0..cols {
                let nx = 1.0 - (col as f32 / cols as f32);
                let dist = (nx * nx * 1.15 + ny * ny * 1.4).sqrt();
                let light = (1.0 - dist).max(0.0).powf(1.35) * 0.92;
                if light > bayer(col, row) {
                    let at = point(b.origin.x + px(col as f32 * CELL + 0.4), b.origin.y + px(row as f32 * CELL + 0.4));
                    window.paint_quad(fill(Bounds::new(at, dot), tint));
                }
            }
        }
    })
    .size_full()
    .into_any_element()
}

/// Horizontal Bayer-dither progress / proportion strip with optional halftone fade toward the right edge.
pub fn dither_bar(value: f64, color: Hsla, rows: usize, cell: f32, fade_tail: bool, l: &Look) -> AnyElement {
    let value = value.clamp(0.0, 1.0);
    let dim = l.ink.opacity(if l.paper.l < 0.5 { 0.085 } else { 0.075 });
    let ground = l.ink.opacity(if l.paper.l < 0.5 { 0.04 } else { 0.03 });
    let height = cell * rows as f32 + 4.0;
    div()
        .w_full()
        .h(px(height))
        .px(px(2.0))
        .py(px(2.0))
        .rounded(px(4.0))
        .bg(ground)
        .child(
            canvas(|_, _, _| {}, move |b, _, window, _| {
                let cols = ((f32::from(b.size.width) / cell) as usize).max(1);
                let full = if value <= 0.0 {
                    0
                } else {
                    ((value * cols as f64).round() as usize).clamp(2.min(cols), cols)
                };
                let dot = size(px((cell - 0.7).max(1.0)), px((cell - 0.7).max(1.0)));
                for row in 0..rows {
                    for col in 0..cols {
                        let lit = if col < full {
                            let t = col as f32 / full.max(1) as f32;
                            if fade_tail {
                                1.08 - 0.48 * t * t
                            } else {
                                // Quotas stay dense across the active span and soften just at the leading edge.
                                if col + 2 >= full { 0.78 } else { 1.02 - 0.16 * t }
                            }
                        } else {
                            0.0
                        };
                        let at = point(b.origin.x + px(col as f32 * cell + 0.35), b.origin.y + px(row as f32 * cell + 0.35));
                        window.paint_quad(fill(Bounds::new(at, dot), if lit > bayer(col, row) { color } else { dim }));
                    }
                }
            })
            .size_full(),
        )
        .into_any_element()
}

/// Multi-segment horizontal Bayer-dither stacked ribbon (for token composition breakdown).
pub fn dither_ribbon(segments: Vec<(f64, Hsla)>, height: f32, l: &Look) -> AnyElement {
    let dim = l.ink.opacity(if l.paper.l < 0.5 { 0.08 } else { 0.065 });
    let ground = l.ink.opacity(if l.paper.l < 0.5 { 0.045 } else { 0.03 });
    div()
        .w_full()
        .h(px(height))
        .p(px(3.0))
        .rounded(px(7.0))
        .bg(ground)
        .border_1()
        .border_color(l.ink.opacity(0.08))
        .child(
            canvas(|_, _, _| {}, move |b, _, window, _| {
                const CELL: f32 = 3.0;
                let cols = ((f32::from(b.size.width) / CELL) as usize).max(1);
                let rows = ((f32::from(b.size.height) / CELL) as usize).max(1);
                let total: f64 = segments.iter().map(|s| s.0.max(0.0)).sum();
                let dot = size(px(CELL - 0.75), px(CELL - 0.75));
                if total <= 0.0 {
                    for row in 0..rows {
                        for col in 0..cols {
                            let at = point(b.origin.x + px(col as f32 * CELL + 0.35), b.origin.y + px(row as f32 * CELL + 0.35));
                            window.paint_quad(fill(Bounds::new(at, dot), dim));
                        }
                    }
                    return;
                }
                // Map each column to a segment with a 1-column breather between non-empty bands.
                let mut col_map: Vec<Option<(Hsla, f32)>> = vec![None; cols];
                let non_empty: Vec<(f64, Hsla)> = segments.into_iter().filter(|s| s.0 > 0.0).collect();
                let gaps = non_empty.len().saturating_sub(1);
                let usable = cols.saturating_sub(gaps);
                let mut cursor = 0usize;
                for (idx, (val, col_hue)) in non_empty.iter().enumerate() {
                    let share = (*val / total).clamp(0.0, 1.0);
                    let width = if idx + 1 == non_empty.len() {
                        cols.saturating_sub(cursor)
                    } else {
                        ((share * usable as f64).round() as usize).max(2).min(cols.saturating_sub(cursor))
                    };
                    for i in 0..width {
                        if cursor + i < cols {
                            let local = i as f32 / width.max(1) as f32;
                            col_map[cursor + i] = Some((*col_hue, local));
                        }
                    }
                    cursor = cursor.saturating_add(width + 1);
                }
                for row in 0..rows {
                    let ry = row as f32 / rows.max(1) as f32;
                    for col in 0..cols {
                        let at = point(b.origin.x + px(col as f32 * CELL + 0.35), b.origin.y + px(row as f32 * CELL + 0.35));
                        let paint = match col_map[col] {
                            Some((hue, local)) => {
                                // Crisp top highlight and gentle Bayer fade across the segment width.
                                let density = (1.06 - 0.36 * local - 0.14 * ry).clamp(0.38, 1.0);
                                if density > bayer(col, row) { hue } else { hue.opacity(0.20) }
                            }
                            None => dim,
                        };
                        window.paint_quad(fill(Bounds::new(at, dot), paint));
                    }
                }
            })
            .size_full(),
        )
        .into_any_element()
}

/// Interactive stacked Bayer-dither bar chart for daily tokens or API-equivalent USD cost.
pub fn dither_timeline_chart(
    timeline: Vec<TimelineDay>,
    agent_order: Vec<String>,
    cost_mode: bool,
    hovered: Option<usize>,
    l: Look,
    on_hover: Rc<dyn Fn(Option<usize>, &mut App)>,
) -> AnyElement {
    let max_val = timeline
        .iter()
        .map(|d| if cost_mode { d.total_cost } else { d.total_tokens as f64 })
        .fold(0.0f64, f64::max)
        .max(if cost_mode { 1.0 } else { 1000.0 });

    // Precompute stacked normalized segments per day: Vec<(agent_color, value)>.
    let series: Vec<Vec<(Hsla, f64)>> = timeline
        .iter()
        .map(|day| {
            let mut segs: Vec<(Hsla, f64)> = Vec::new();
            for agent in &agent_order {
                if let Some((_, tok, cost)) = day.by_agent.iter().find(|(a, _, _)| a == agent) {
                    let v = if cost_mode { *cost } else { *tok as f64 };
                    if v > 0.0 {
                        segs.push((agent_color(agent, &l), v));
                    }
                }
            }
            // Any extra agent not in `agent_order`.
            for (a, tok, cost) in &day.by_agent {
                if !agent_order.contains(a) {
                    let v = if cost_mode { *cost } else { *tok as f64 };
                    if v > 0.0 {
                        segs.push((agent_color(a, &l), v));
                    }
                }
            }
            if segs.is_empty() {
                let v = if cost_mode { day.total_cost } else { day.total_tokens as f64 };
                if v > 0.0 {
                    segs.push((l.ink, v));
                }
            }
            segs
        })
        .collect();

    let count = timeline.len().max(1);
    let y_labels = [
        if cost_mode { format_usd(max_val) } else { format_tokens(max_val.round() as u64) },
        if cost_mode { format_usd(max_val * 0.5) } else { format_tokens((max_val * 0.5).round() as u64) },
        if cost_mode { "$0".into() } else { "0".into() },
    ];

    // Pick evenly spaced X-axis labels that never overlap.
    let step = match count {
        0..=8 => 1,
        9..=18 => 3,
        19..=40 => 5,
        _ => 12,
    };
    let x_ticks: Vec<(usize, String)> = timeline
        .iter()
        .enumerate()
        .filter(|(i, _)| *i == 0 || *i + 1 == count || *i % step == 0)
        .map(|(i, d)| (i, d.label.clone()))
        .collect();

    let plot_bounds = Rc::new(Cell::new(Bounds::<Pixels>::default()));
    let plot_bounds_paint = plot_bounds.clone();
    let hover_cb_move = on_hover.clone();
    let hover_cb_exit = on_hover;
    let grid_line = l.ink.opacity(0.08);
    let bg_dot = l.ink.opacity(if l.paper.l < 0.5 { 0.045 } else { 0.038 });
    let hover_halo = l.ink.opacity(if l.paper.l < 0.5 { 0.07 } else { 0.05 });

    let plot = div()
        .id("usage-dither-timeline")
        .flex_1()
        .h(px(196.0))
        .relative()
        .cursor_crosshair()
        .on_mouse_move(move |ev: &MouseMoveEvent, _, cx| {
            let b = plot_bounds.get();
            let w = f32::from(b.size.width);
            if w <= 1.0 {
                return;
            }
            let rel = (f32::from(ev.position.x - b.origin.x) / w).clamp(0.0, 0.9999);
            let idx = (rel * count as f32) as usize;
            let idx = idx.min(count.saturating_sub(1));
            hover_cb_move(Some(idx), cx);
        })
        .on_hover(move |inside, _, cx| {
            if !inside {
                hover_cb_exit(None, cx);
            }
        })
        .child(
            canvas(
                move |bounds, _, _| {
                    plot_bounds_paint.set(bounds);
                },
                move |b, _, window, _| {
                    let (w, h) = (f32::from(b.size.width), f32::from(b.size.height));
                    if w < 10.0 || h < 10.0 {
                        return;
                    }
                    // Subtle architectural dot gridlines at 0%, 50%, 100%.
                    for frac in [0.0f32, 0.5, 1.0] {
                        let y = b.origin.y + px(frac * (h - 2.0));
                        window.paint_quad(fill(Bounds::new(point(b.origin.x, y), size(px(w), px(1.0))), grid_line));
                    }

                    let slot_w = w / count as f32;
                    let gap = (slot_w * 0.22).clamp(2.0, 10.0);
                    let bar_w = (slot_w - gap).max(3.0);
                    let cell: f32 = if count > 45 { 2.5 } else { 3.0 };
                    let cols_per_bar = ((bar_w / cell).floor() as usize).max(1);
                    let total_rows = ((h / cell).floor() as usize).max(1);
                    let dot = size(px((cell - 0.7).max(1.2)), px((cell - 0.7).max(1.2)));

                    for (i, segs) in series.iter().enumerate() {
                        let x0 = f32::from(b.origin.x) + i as f32 * slot_w + gap * 0.5;
                        let is_hot = hovered == Some(i);
                        let dim_factor = if hovered.is_some() && !is_hot { 0.36 } else { 1.0 };

                        if is_hot {
                            let halo = Bounds::new(
                                point(px(f32::from(b.origin.x) + i as f32 * slot_w), b.origin.y),
                                size(px(slot_w), px(h)),
                            );
                            window.paint_quad(fill(halo, hover_halo));
                        }

                        // Compute row ranges from bottom (row 0) upward for each stacked segment.
                        let mut ranges: Vec<(usize, usize, Hsla)> = Vec::new();
                        let mut cum = 0.0f64;
                        let mut prev_row = 0usize;
                        for (color, val) in segs {
                            cum += *val;
                            let top_row = ((cum / max_val) * total_rows as f64).round() as usize;
                            let top_row = top_row.clamp(prev_row + 1, total_rows);
                            ranges.push((prev_row, top_row, *color));
                            prev_row = top_row;
                            if prev_row >= total_rows {
                                break;
                            }
                        }
                        let bar_top = prev_row;

                        let pad_x = (bar_w - cols_per_bar as f32 * cell).max(0.0) * 0.5;
                        for r in 0..total_rows {
                            let py_top = f32::from(b.origin.y) + h - (r as f32 + 1.0) * cell;
                            if r >= bar_top {
                                // Faint empty telemetry dots on every 2nd row to keep GPU quads lean and airy.
                                if r % 2 == 0 && cols_per_bar <= 14 {
                                    for c in (0..cols_per_bar).step_by(2) {
                                        let px_left = x0 + pad_x + c as f32 * cell + 0.35;
                                        window.paint_quad(fill(Bounds::new(point(px(px_left), px(py_top + 0.35)), dot), bg_dot));
                                    }
                                }
                                continue;
                            }
                            let Some((seg_bot, seg_top, seg_color)) = ranges.iter().find(|(lo, hi, _)| r >= *lo && r < *hi) else {
                                continue;
                            };
                            let seg_h = (seg_top - seg_bot).max(1) as f32;
                            let local_y = (r - seg_bot) as f32 / seg_h; // 0 at bottom, ~1 at top of segment
                            let is_cap = r + 1 == bar_top;
                            // Bright dense crown at top, smooth Bayer halftone gradient toward bottom.
                            let density = if is_cap {
                                1.05
                            } else {
                                (0.56 + 0.44 * local_y).clamp(0.45, 0.99)
                            };
                            let paint_on = seg_color.opacity(dim_factor);
                            let paint_off = seg_color.opacity(0.14 * dim_factor);
                            for c in 0..cols_per_bar {
                                let px_left = x0 + pad_x + c as f32 * cell + 0.35;
                                let threshold = bayer(c + i * 3, total_rows - r);
                                let colour = if density > threshold { paint_on } else { paint_off };
                                window.paint_quad(fill(Bounds::new(point(px(px_left), px(py_top + 0.35)), dot), colour));
                            }
                        }
                    }
                },
            )
            .size_full(),
        );

    let y_axis = div()
        .w(px(54.0))
        .h(px(196.0))
        .flex_none()
        .flex()
        .flex_col()
        .justify_between()
        .items_end()
        .pr(px(8.0))
        .text_size(px(10.5))
        .text_color(l.soft)
        .font_features(FontFeatures(std::sync::Arc::new(vec![("tnum".into(), 1)])))
        .children(y_labels.into_iter().map(|lbl| div().line_height(px(12.0)).child(lbl)));

    let x_axis = div()
        .pl(px(54.0))
        .h(px(18.0))
        .w_full()
        .relative()
        .text_size(px(10.0))
        .text_color(l.soft)
        .font_features(FontFeatures(std::sync::Arc::new(vec![("tnum".into(), 1)])))
        .children(x_ticks.into_iter().map(|(idx, lbl)| {
            let frac = (idx as f32 + 0.5) / count as f32;
            let align = if idx == 0 {
                div().left_0()
            } else if idx + 1 == count {
                div().right_0()
            } else {
                div().left(relative(frac)).ml(px(-16.0))
            };
            align.absolute().top(px(3.0)).whitespace_nowrap().child(lbl)
        }));

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(div().w_full().flex().items_stretch().child(y_axis).child(plot))
        .child(x_axis)
        .into_any_element()
}

/// 12-week Bayer-dithered calendar heatmap (Monday..Sunday rows × 12 week columns).
pub fn dither_heatmap(
    cells: Vec<HeatmapCell>,
    hovered: Option<usize>,
    accent: Hsla,
    l: Look,
    on_hover: Rc<dyn Fn(Option<usize>, &mut App)>,
) -> AnyElement {
    const WEEKS: usize = 12;
    const DAYS: usize = 7;
    const TILE: f32 = 15.0;
    const GAP: f32 = 4.0;
    let grid_w = WEEKS as f32 * TILE + (WEEKS - 1) as f32 * GAP;
    let grid_h = DAYS as f32 * TILE + (DAYS - 1) as f32 * GAP;

    let bounds_cell = Rc::new(Cell::new(Bounds::<Pixels>::default()));
    let bounds_paint = bounds_cell.clone();
    let on_move = on_hover.clone();
    let on_exit = on_hover;
    let empty_bg = l.ink.opacity(if l.paper.l < 0.5 { 0.065 } else { 0.055 });
    let future_bg = l.ink.opacity(0.025);
    let ring = l.ink.opacity(0.55);

    let day_labels = [t!("L"), t!("M"), t!("X"), t!("J"), t!("V"), t!("S"), t!("D")];
    let labels_col = div()
        .w(px(16.0))
        .h(px(grid_h))
        .flex_none()
        .flex()
        .flex_col()
        .justify_between()
        .text_size(px(9.5))
        .text_color(l.soft)
        .children(day_labels.into_iter().map(|d| div().h(px(TILE)).flex().items_center().child(d)));

    let matrix = div()
        .id("usage-dither-heatmap")
        .w(px(grid_w))
        .h(px(grid_h))
        .flex_none()
        .cursor_pointer()
        .on_mouse_move(move |ev: &MouseMoveEvent, _, cx| {
            let b = bounds_cell.get();
            let rx = f32::from(ev.position.x - b.origin.x);
            let ry = f32::from(ev.position.y - b.origin.y);
            if rx < 0.0 || ry < 0.0 {
                on_move(None, cx);
                return;
            }
            let week = (rx / (TILE + GAP)) as usize;
            let dow = (ry / (TILE + GAP)) as usize;
            if week < WEEKS && dow < DAYS {
                let idx = week * DAYS + dow;
                on_move(Some(idx), cx);
            } else {
                on_move(None, cx);
            }
        })
        .on_hover(move |inside, _, cx| {
            if !inside {
                on_exit(None, cx);
            }
        })
        .child(
            canvas(
                move |b, _, _| bounds_paint.set(b),
                move |b, _, window, _| {
                    const SUB: usize = 4;
                    let sub_step = (TILE - 2.0) / SUB as f32;
                    let sub_dot = size(px(sub_step - 0.6), px(sub_step - 0.6));

                    for week in 0..WEEKS {
                        for dow in 0..DAYS {
                            let idx = week * DAYS + dow;
                            let Some(cell) = cells.get(idx) else { continue };
                            let tx = f32::from(b.origin.x) + week as f32 * (TILE + GAP);
                            let ty = f32::from(b.origin.y) + dow as f32 * (TILE + GAP);
                            let tile_bounds = Bounds::new(point(px(tx), px(ty)), size(px(TILE), px(TILE)));

                            if cell.future {
                                window.paint_quad(fill(tile_bounds, future_bg).corner_radii(px(3.0)));
                                continue;
                            }

                            let base = if cell.intensity <= 0.0 {
                                empty_bg
                            } else {
                                accent.opacity(0.11 + 0.14 * cell.intensity)
                            };
                            let mut quad = fill(tile_bounds, base).corner_radii(px(3.0));
                            if hovered == Some(idx) {
                                quad = quad.border_widths(px(1.2)).border_color(ring);
                            }
                            window.paint_quad(quad);

                            if cell.intensity > 0.0 {
                                // 4×4 Bayer sub-matrix inside each calendar day cell!
                                let fill_color = accent.opacity(0.55 + 0.45 * cell.intensity);
                                for sy in 0..SUB {
                                    for sx in 0..SUB {
                                        let thresh = bayer(sx * 2 + (week % 2), sy * 2 + (dow % 2));
                                        if cell.intensity * 1.04 > thresh {
                                            let px_x = tx + 1.2 + sx as f32 * sub_step;
                                            let px_y = ty + 1.2 + sy as f32 * sub_step;
                                            window.paint_quad(fill(Bounds::new(point(px(px_x), px(px_y)), sub_dot), fill_color));
                                        }
                                    }
                                }
                            }
                        }
                    }
                },
            )
            .size_full(),
        );

    div().flex().items_center().gap(px(6.0)).child(labels_col).child(matrix).into_any_element()
}
