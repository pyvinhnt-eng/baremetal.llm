//! Chat workspace: header strip, conversation, telemetry, composer, keyboard.
//! OWNER: Agent A (Wave 2 integration).

use super::keyboard::render_keycaps;
use super::{
    draw_button_clipped, draw_text, fit_fields, format_opt_bytes, format_rate, format_temp,
    format_ttft, system, Field, Layout,
};
use crate::app::{App, HitAction};
use crate::engine::BenchStatus;
use crate::render::Canvas;
use alloc::format;
use alloc::string::String;
use platform_api::Rect;

pub(crate) const COMPOSER_BUTTON_PADDING: u32 = 4;
pub(crate) const COMPOSER_BUTTONS: [(&str, HitAction); 5] = [
    ("Send", HitAction::ChatSend),
    ("Stop", HitAction::ChatStop),
    ("New", HitAction::ChatNew),
    ("Clear", HitAction::ChatClear),
    ("Telem", HitAction::ChatToggleTelemetry),
];

fn render_perf_strip(app: &App, canvas: &mut Canvas, layout: &Layout, rect: Rect) {
    if rect.w == 0 || rect.h == 0 {
        return;
    }
    let theme = &layout.theme;
    canvas.fill_rect(rect, theme.surface);
    canvas.fill_rect(
        Rect {
            x: rect.x,
            y: rect.y + rect.h.saturating_sub(1),
            w: rect.w,
            h: 1,
        },
        theme.border,
    );
    let cols = (rect.w / layout.font_w.max(1)).max(1) as usize;
    let pad = layout.font_w / 2;
    let text_x = rect.x.saturating_add(pad);
    let text_cols = (rect.w.saturating_sub(pad.saturating_mul(2)) / layout.font_w.max(1)).max(1);
    let _ = cols;

    let model_name = app.model_display_name();
    let quant = app.model_quant_display();
    let limit = if app.stats.context_limit > 0 {
        format!("{}", app.stats.context_limit)
    } else {
        String::from("N/A")
    };
    let ctx = format!("{}/{}", app.stats.context_used, limit);
    let state = match &app.cfg.state {
        crate::model_host::ModelState::Ready(_) if app.engine_active => "generating",
        crate::model_host::ModelState::Ready(_) => "idle",
        crate::model_host::ModelState::Failed { .. } => "no model",
        crate::model_host::ModelState::Loading | crate::model_host::ModelState::Unloading => {
            "loading"
        }
        crate::model_host::ModelState::Unloaded => "no model",
    };
    let pre = format_rate(app.metrics.prefill_tok_s.or(app.stats.prefill_tok_s));
    let dec = format_rate(app.metrics.decode_tok_s.or(app.stats.decode_tok_s));
    let ttft = format_ttft(app.metrics.ttft_ms.or(app.stats.ttft_ms));
    let itl = match app.metrics.itl_p50_ms {
        Some(v) if v.is_finite() && v > 0.0 => format!("{:.1}ms", v),
        _ => String::from("N/A"),
    };
    let mem = format_opt_bytes(
        app.memory
            .engine_current_bytes
            .or(app.stats.engine_memory_bytes),
    );
    let temp = format_temp(app.temp_mc);
    let notice = app.thermal_notice();
    let row_h = layout.font_h;
    if text_cols >= 60 {
        let header = fit_fields(
            &[
                Field {
                    label: "model",
                    value: &model_name,
                },
                Field {
                    label: "quant",
                    value: quant,
                },
                Field {
                    label: "backend",
                    value: app.backend_name(),
                },
                Field {
                    label: "ctx",
                    value: &ctx,
                },
                Field {
                    label: "",
                    value: state,
                },
            ],
            text_cols as usize,
        );
        if rect.h >= row_h {
            draw_text(
                canvas,
                layout,
                (text_x, rect.y),
                text_cols,
                &header,
                theme.text,
                theme.surface,
            );
        }
        if rect.h >= row_h.saturating_mul(2) {
            let fields = [
                Field {
                    label: "pre",
                    value: &pre,
                },
                Field {
                    label: "dec",
                    value: &dec,
                },
                Field {
                    label: "ttft",
                    value: &ttft,
                },
                Field {
                    label: "itl",
                    value: &itl,
                },
                Field {
                    label: "mem",
                    value: &mem,
                },
                Field {
                    label: "T",
                    value: &temp,
                },
            ];
            let line = if let Some(notice) = notice.as_deref() {
                let suffix = if app.thermal_prompt_queued() {
                    format!("{} - prompt queued", notice)
                } else {
                    String::from(notice)
                };
                fit_fields(
                    &[
                        Field {
                            label: "",
                            value: &suffix,
                        },
                        Field {
                            label: "dec",
                            value: &dec,
                        },
                        Field {
                            label: "pre",
                            value: &pre,
                        },
                    ],
                    text_cols as usize,
                )
            } else {
                fit_fields(&fields, text_cols as usize)
            };
            let fg = if notice.is_some() {
                theme.warning
            } else {
                theme.text_dim
            };
            draw_text(
                canvas,
                layout,
                (text_x, rect.y.saturating_add(row_h)),
                text_cols,
                &line,
                fg,
                theme.surface,
            );
        }
    } else {
        // Narrow (landscape split column): compact two-line header without
        // truncating every word to one letter.
        let header = fit_fields(
            &[
                Field {
                    label: "",
                    value: &model_name,
                },
                Field {
                    label: "",
                    value: quant,
                },
                Field {
                    label: "ctx",
                    value: &ctx,
                },
                Field {
                    label: "",
                    value: state,
                },
            ],
            text_cols as usize,
        );
        if rect.h >= row_h {
            draw_text(
                canvas,
                layout,
                (text_x, rect.y),
                text_cols,
                &header,
                theme.text,
                theme.surface,
            );
        }
        if rect.h >= row_h.saturating_mul(2) {
            let line = if let Some(notice) = notice.as_deref() {
                let suffix = if app.thermal_prompt_queued() {
                    format!("{} - prompt queued", notice)
                } else {
                    String::from(notice)
                };
                fit_fields(
                    &[
                        Field {
                            label: "",
                            value: &suffix,
                        },
                        Field {
                            label: "dec",
                            value: &dec,
                        },
                    ],
                    text_cols as usize,
                )
            } else {
                fit_fields(
                    &[
                        Field {
                            label: "",
                            value: app.backend_name(),
                        },
                        Field {
                            label: "dec",
                            value: &dec,
                        },
                        Field {
                            label: "pre",
                            value: &pre,
                        },
                    ],
                    text_cols as usize,
                )
            };
            let fg = if notice.is_some() {
                theme.warning
            } else {
                theme.text_dim
            };
            draw_text(
                canvas,
                layout,
                (text_x, rect.y.saturating_add(row_h)),
                text_cols,
                &line,
                fg,
                theme.surface,
            );
        }
    }
}

fn render_prompt(app: &App, canvas: &mut Canvas, layout: &Layout, rect: Rect) {
    if rect.w == 0 || rect.h == 0 {
        return;
    }
    let theme = &layout.theme;
    canvas.fill_rect(rect, theme.background);
    let y = rect
        .y
        .saturating_add(rect.h.saturating_sub(layout.font_h) / 2);
    draw_text(
        canvas,
        layout,
        (rect.x.saturating_add(layout.font_w / 2), y),
        2,
        "> ",
        theme.user_prompt,
        theme.background,
    );
    let content_x = rect.x.saturating_add(layout.font_w.saturating_mul(2));
    let content_cols = (rect.w.saturating_sub(layout.font_w.saturating_mul(3))
        / layout.font_w.max(1))
    .max(1) as usize;
    let prompt = &app.chat.prompt;
    let cursor = app.chat.cursor.min(prompt.len());
    let view_start = if cursor >= content_cols {
        cursor + 1 - content_cols
    } else {
        0
    };
    for i in 0..content_cols {
        let index = view_start + i;
        let x = content_x.saturating_add((i as u32).saturating_mul(layout.font_w));
        if x.saturating_add(layout.font_w) > rect.x.saturating_add(rect.w) {
            break;
        }
        if index == cursor {
            let ch = prompt.get(index).copied().unwrap_or(' ');
            canvas.blit_glyph(layout.font, x, y, ch, theme.background, theme.text);
        } else if let Some(&ch) = prompt.get(index) {
            canvas.blit_glyph(layout.font, x, y, ch, theme.text, theme.background);
        } else {
            break;
        }
    }
}

/// Computes composer button rectangles and the prompt rectangle. Labels are
/// budgeted `COMPOSER_BUTTON_PADDING` pixels wider than their glyph run so
/// they never touch or overflow the button border.
pub(crate) fn composer_rects(layout: &Layout) -> (Rect, [Rect; 5]) {
    let rect = layout.plan.composer;
    let n = COMPOSER_BUTTONS.len() as u32;
    let prompt_min = layout
        .font_w
        .saturating_mul(4)
        .max(layout.min_touch.min(rect.w / 3));
    let mut widths: [u32; 5] = [0; 5];
    let mut sum = 0u32;
    for (i, (label, _)) in COMPOSER_BUTTONS.iter().enumerate() {
        let ideal = layout.min_touch.max(
            (label.chars().count() as u32)
                .saturating_mul(layout.font_w)
                .saturating_add(COMPOSER_BUTTON_PADDING),
        );
        widths[i] = ideal;
        sum = sum.saturating_add(ideal);
    }
    let available_buttons = rect.w.saturating_sub(prompt_min);
    if sum > available_buttons {
        let per = (available_buttons / n).max(1);
        for w in widths.iter_mut() {
            *w = per;
        }
        sum = per.saturating_mul(n);
    }
    let buttons_w = sum.min(rect.w.saturating_sub(layout.font_w));
    let prompt_w = rect.w.saturating_sub(buttons_w);
    let prompt_rect = Rect {
        x: rect.x,
        y: rect.y,
        w: prompt_w,
        h: rect.h,
    };
    let mut rects = [Rect::default(); 5];
    let mut bx = rect.x.saturating_add(prompt_rect.w);
    for (i, slot) in rects.iter_mut().enumerate() {
        let remaining_w = rect.x.saturating_add(rect.w).saturating_sub(bx);
        let w = if i + 1 == COMPOSER_BUTTONS.len() {
            remaining_w
        } else {
            widths[i].min(remaining_w)
        };
        *slot = Rect {
            x: bx,
            y: rect.y,
            w,
            h: rect.h,
        };
        bx = bx.saturating_add(w);
    }
    (prompt_rect, rects)
}

fn render_composer(app: &mut App, canvas: &mut Canvas, layout: &Layout) {
    let rect = layout.plan.composer;
    if rect.w == 0 || rect.h == 0 {
        return;
    }
    let theme = &layout.theme;
    canvas.fill_rect(rect, theme.background);
    canvas.fill_rect(
        Rect {
            x: rect.x,
            y: rect.y,
            w: rect.w,
            h: 1,
        },
        theme.border,
    );
    let (prompt_rect, brects) = composer_rects(layout);
    render_prompt(app, canvas, layout, prompt_rect);
    app.hit(prompt_rect, HitAction::ChatFocusPrompt);
    let armed = app.confirm.armed().map(|a| a.rect);
    for (i, (label, action)) in COMPOSER_BUTTONS.iter().enumerate() {
        let brect = brects[i];
        let active = match action {
            HitAction::ChatClear => armed == Some(brect),
            HitAction::ChatToggleTelemetry => app.telemetry_expanded,
            _ => false,
        };
        let enabled = match action {
            HitAction::ChatSend => {
                app.is_model_ready() && !app.engine_active && !app.chat.prompt.is_empty()
            }
            HitAction::ChatStop => app.engine_active || app.thermal_prompt_queued(),
            HitAction::ChatNew | HitAction::ChatClear | HitAction::ChatToggleTelemetry => true,
            _ => true,
        };
        let shown_label = if matches!(action, HitAction::ChatClear) && active {
            "OK?"
        } else {
            *label
        };
        draw_button_clipped(canvas, layout, brect, shown_label, active, enabled);
        app.hit(brect, *action);
    }
}

/// Overlays a 1px strikethrough across any transcript row whose cells are
/// marked with the struck background (rolled-back / not-sent lines).
fn render_strike_overlay(app: &App, canvas: &mut Canvas, layout: &Layout, conv: Rect) {
    let theme = layout.theme;
    let fw = layout.font_w.max(1);
    let fh = layout.font_h.max(1);
    let rows = conv.h / fh;
    let cols = conv.w / fw;
    let thickness = (fh / 16).max(1);
    for r in 0..rows {
        let mut first: Option<u32> = None;
        let mut last: Option<u32> = None;
        for c in 0..cols {
            if let Some(cell) = app.chat.grid.cell(r as usize, c as usize) {
                if cell.bg == theme.surface && cell.ch != ' ' && cell.ch != '\0' {
                    if first.is_none() {
                        first = Some(c);
                    }
                    last = Some(c);
                }
            }
        }
        if let (Some(f), Some(l)) = (first, last) {
            let rect = Rect {
                x: conv.x.saturating_add(f.saturating_mul(fw)),
                y: conv
                    .y
                    .saturating_add(r.saturating_mul(fh))
                    .saturating_add(fh / 2),
                w: l.saturating_sub(f).saturating_add(1).saturating_mul(fw),
                h: thickness,
            };
            canvas.fill_rect(rect, theme.text_dim);
        }
    }
}

/// Renders the Chat workspace.
pub fn render(app: &mut App, canvas: &mut Canvas, layout: &Layout) {
    let plan = layout.plan;
    render_perf_strip(app, canvas, layout, plan.perf_strip);
    if plan.conversation.w > 0 && plan.conversation.h > 0 {
        app.chat.grid.render(canvas, plan.conversation, layout.font);
        render_strike_overlay(app, canvas, layout, plan.conversation);
    }
    if plan.telemetry.w > 0 && plan.telemetry.h > 0 {
        system::render_telemetry_panel(app, canvas, layout, plan.telemetry);
    }
    if plan.perf_panel.w > 0 && plan.perf_panel.h > 0 {
        system::render_perf_monitor(app, canvas, layout, plan.perf_panel);
    }
    render_composer(app, canvas, layout);
    if plan.keyboard_shown() {
        let theme = layout.theme;
        canvas.fill_rect(plan.keyboard, theme.surface);
        render_keycaps(app.keycaps(), canvas, layout);
    }
    let _ = matches!(app.bench_status, BenchStatus::Running { .. });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::FontChoice;
    use crate::render::{Theme, ThemeId};
    use crate::screens::LayoutOptions;
    use platform_api::{FramebufferInfo, PixelFormat};

    #[test]
    fn composer_button_labels_fit_with_padding_from_320_to_2400() {
        let theme = Theme::get(ThemeId::PhosphorGreen);
        for w in [
            320u32, 360, 480, 640, 720, 768, 800, 1024, 1080, 1280, 1440, 1920, 2400,
        ] {
            let info = FramebufferInfo {
                width: w,
                height: 1024,
                stride_bytes: w * 4,
                format: PixelFormat::Xrgb8888,
            };
            let layout = Layout::build(info, FontChoice::Auto, theme, &LayoutOptions::default());
            let (prompt, rects) = composer_rects(&layout);
            let composer = layout.plan.composer;
            assert!(prompt.w > 0, "prompt width at {w}");
            assert_eq!(prompt.x, composer.x);
            for (i, (label, _)) in COMPOSER_BUTTONS.iter().enumerate() {
                let rect = rects[i];
                assert!(rect.w > 0 && rect.h > 0, "button {label} at {w}");
                assert!(rect.x >= composer.x && rect.x + rect.w <= composer.x + composer.w);
                assert!(rect.y >= composer.y && rect.y + rect.h <= composer.y + composer.h);
                let label_w = (label.chars().count() as u32) * layout.font_w;
                assert!(
                    label_w + COMPOSER_BUTTON_PADDING <= rect.w,
                    "label {label} width {label_w} + pad {} > rect {} at width {w}",
                    COMPOSER_BUTTON_PADDING,
                    rect.w
                );
            }
            for i in 0..5 {
                for j in (i + 1)..5 {
                    assert!(
                        rects[i].x + rects[i].w <= rects[j].x
                            || rects[j].x + rects[j].w <= rects[i].x,
                        "button rects overlap at width {w}"
                    );
                }
            }
            assert!(prompt.x + prompt.w <= rects[0].x);
        }
    }
}
