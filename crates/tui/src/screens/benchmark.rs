//! Benchmark screen: editable BenchRequest fields, run controls, progress,
//! result view and verbatim export status.
//! OWNER: Agent A (Wave 2 integration).

use super::{draw_button_clipped, draw_text, draw_text_block, fit_fields, Field, Layout};
use crate::app::{App, HitAction, Setting};
use crate::engine::BenchStatus;
use crate::render::Canvas;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use platform_api::Rect;

pub(crate) const ROWS: [Setting; 14] = [
    Setting::BenchModel,
    Setting::Backend,
    Setting::ContextLen,
    Setting::PromptTokens,
    Setting::OutputTokens,
    Setting::Workers,
    Setting::MeasuredRuns,
    Setting::WarmupRuns,
    Setting::StopAtEos,
    Setting::UiEnabled,
    Setting::Temperature,
    Setting::TopK,
    Setting::TopP,
    Setting::Seed,
];

pub(crate) fn row_setting(index: usize) -> Option<Setting> {
    ROWS.get(index).copied()
}

fn row_label(index: usize) -> (&'static str, &'static str) {
    match index {
        0 => ("MODEL", "benchmark model"),
        1 => ("ENGINE", "backend"),
        2 => ("", "context length"),
        3 => ("", "prompt tokens"),
        4 => ("", "output tokens"),
        5 => ("", "workers"),
        6 => ("RUNS", "measured reps"),
        7 => ("", "warm-up runs"),
        8 => ("", "stop at EOS"),
        9 => ("", "render UI during bench"),
        10 => ("SAMPLER", "temperature"),
        11 => ("", "top-k"),
        12 => ("", "top-p"),
        13 => ("", "seed"),
        _ => ("", ""),
    }
}

fn value_text(app: &App, setting: Setting) -> String {
    let s = &app.settings;
    match setting {
        Setting::BenchModel => {
            if app.cfg.models.is_empty() {
                app.model_display_name()
            } else {
                let idx = s.bench_model.min(app.cfg.models.len() - 1);
                app.cfg.models[idx].clone()
            }
        }
        Setting::Backend => app.backend_for_index(s.backend),
        Setting::ContextLen => format!("{}", s.context_len),
        Setting::PromptTokens => format!("{}", s.prompt_tokens),
        Setting::OutputTokens => format!("{}", s.output_tokens),
        Setting::Workers => format!("{}", s.workers),
        Setting::MeasuredRuns => format!("{}", s.measured_runs),
        Setting::WarmupRuns => format!("{}", s.warmup_runs),
        Setting::StopAtEos => String::from(if s.stop_at_eos { "yes" } else { "no" }),
        Setting::UiEnabled => String::from(if s.ui_enabled { "yes" } else { "no" }),
        Setting::Temperature => format!("{:.2}", s.temperature),
        Setting::TopK => format!("{}", s.top_k),
        Setting::TopP => format!("{:.2}", s.top_p),
        Setting::Seed => format!("{}", s.seed),
        _ => String::new(),
    }
}

fn render_rows(app: &mut App, canvas: &mut Canvas, layout: &Layout, area: Rect) {
    if area.w == 0 || area.h == 0 {
        return;
    }
    let theme = layout.theme;
    let fh = layout.font_h;
    let row_h = layout.row_height().max(1);
    let visible = (area.h / row_h).max(1) as usize;
    let selected = app.bench_selected.min(ROWS.len() - 1);
    let start = if selected >= visible {
        (selected + 1 - visible).min(ROWS.len().saturating_sub(visible))
    } else {
        0
    };
    let control_w = layout.min_touch.max(layout.font_w.saturating_mul(2));
    let dec_w = control_w.min(area.w / 4).max(1);
    let min_label_w = layout.font_w.saturating_mul(8).min(area.w / 3);
    let max_value_w = area
        .w
        .saturating_sub(dec_w.saturating_mul(2))
        .saturating_sub(min_label_w);
    let value_col_w = ROWS
        .iter()
        .map(|setting| {
            (value_text(app, *setting).chars().count() as u32)
                .saturating_mul(layout.font_w)
                .saturating_add(layout.font_w.saturating_mul(2))
        })
        .max()
        .unwrap_or(0)
        .max(control_w.max(layout.min_touch.saturating_mul(2)));
    let value_w_target = value_col_w.min(max_value_w).max(control_w.min(area.w / 4));
    for offset in 0..visible {
        let index = start + offset;
        let Some(setting) = ROWS.get(index).copied() else {
            break;
        };
        let row_rect = Rect {
            x: area.x,
            y: area.y.saturating_add((offset as u32).saturating_mul(row_h)),
            w: area.w,
            h: row_h,
        };
        if row_rect.y.saturating_add(row_h) > area.y.saturating_add(area.h) {
            break;
        }
        let is_sel = index == selected;
        let bg = if is_sel {
            theme.surface
        } else {
            theme.background
        };
        canvas.fill_rect(row_rect, bg);
        if is_sel && row_rect.h > 1 {
            canvas.fill_rect(
                Rect {
                    x: row_rect.x,
                    y: row_rect.y,
                    w: 2,
                    h: row_rect.h,
                },
                theme.accent,
            );
        }
        let text_y = row_rect.y.saturating_add(row_rect.h.saturating_sub(fh) / 2);
        let value = value_text(app, setting);
        let dec_x = row_rect
            .x
            .saturating_add(row_rect.w)
            .saturating_sub(dec_w.saturating_mul(2))
            .saturating_sub(value_w_target);
        let inc_x = row_rect.x.saturating_add(row_rect.w).saturating_sub(dec_w);
        let value_x = dec_x.saturating_add(dec_w);
        let value_w = inc_x.saturating_sub(value_x);
        let value_cols = ((value_w.saturating_sub(layout.font_w)) / layout.font_w.max(1)).max(1);

        let (section, label) = row_label(index);
        let marker = if is_sel { "> " } else { "  " };
        let label_text = if section.is_empty() {
            format!("{}{}", marker, label)
        } else {
            format!("{}{}: {}", marker, section, label)
        };
        let label_cols = ((dec_x.saturating_sub(layout.font_w)) / layout.font_w.max(1)).max(1);
        let label_line = fit_fields(
            &[Field {
                label: "",
                value: &label_text,
            }],
            label_cols as usize,
        );
        draw_text(
            canvas,
            layout,
            (row_rect.x.saturating_add(layout.font_w / 2), text_y),
            label_cols,
            &label_line,
            if is_sel { theme.accent } else { theme.text },
            bg,
        );
        let value_line = fit_fields(
            &[Field {
                label: "",
                value: &value,
            }],
            value_cols as usize,
        );
        draw_text(
            canvas,
            layout,
            (value_x.saturating_add(layout.font_w / 2), text_y),
            value_cols,
            &value_line,
            if is_sel { theme.accent } else { theme.text },
            bg,
        );
        let dec_rect = Rect {
            x: dec_x,
            y: row_rect.y,
            w: dec_w,
            h: row_rect.h,
        };
        let inc_rect = Rect {
            x: inc_x,
            y: row_rect.y,
            w: row_rect.w.saturating_sub(inc_x.saturating_sub(row_rect.x)),
            h: row_rect.h,
        };
        draw_button_clipped(canvas, layout, dec_rect, "<", false, true);
        draw_button_clipped(canvas, layout, inc_rect, ">", false, true);
        app.hit(row_rect, HitAction::BenchSelect(index));
        app.hit(dec_rect, HitAction::BenchAdjust { index, delta: -1 });
        app.hit(inc_rect, HitAction::BenchAdjust { index, delta: 1 });
    }
}

fn result_lines(app: &App) -> Vec<String> {
    let mut lines = Vec::new();
    match &app.bench_status {
        BenchStatus::Finished(result) => {
            if result.summary.is_empty() {
                lines.push(String::from("(empty result summary)"));
            } else {
                for line in result.summary.lines() {
                    lines.push(String::from(line));
                }
            }
        }
        BenchStatus::Failed(msg) => lines.push(format!("benchmark failed: {}", msg)),
        BenchStatus::Cancelled => lines.push(String::from("benchmark cancelled")),
        BenchStatus::Idle => lines.push(String::from("N/A (no benchmark result yet)")),
        BenchStatus::Running {
            completed,
            total,
            phase,
        } => lines.push(format!("running {}/{} {}", completed, total, phase)),
    }
    if lines.is_empty() {
        lines.push(String::from("N/A"));
    }
    lines
}

/// Renders the Benchmark screen.
pub fn render(app: &mut App, canvas: &mut Canvas, layout: &Layout) {
    let theme = layout.theme;
    let content = layout.content_rect();
    if content.w == 0 || content.h == 0 {
        return;
    }
    canvas.fill_rect(content, theme.background);
    let fh = layout.font_h;
    let pad = layout.font_w / 2;
    let x = content.x.saturating_add(pad);
    let max_cols = (content.w.saturating_sub(layout.font_w) / layout.font_w.max(1)).max(1);
    let mut y = content.y;

    draw_text(
        canvas,
        layout,
        (x, y),
        max_cols,
        "BENCHMARK",
        theme.accent,
        theme.background,
    );
    y = y.saturating_add(fh);

    // Status line.
    let running = matches!(app.bench_status, BenchStatus::Running { .. });
    let has_result = matches!(app.bench_status, BenchStatus::Finished(_));
    let (status_text, status_fg) = match &app.bench_status {
        BenchStatus::Idle => (String::from("status: idle"), theme.text_dim),
        BenchStatus::Running {
            completed,
            total,
            phase,
        } => (
            format!("status: running {}/{} {}", completed, total, phase),
            theme.accent,
        ),
        BenchStatus::Finished(_) => (
            String::from("status: done (real runner result)"),
            theme.text,
        ),
        BenchStatus::Failed(msg) => (format!("status: failed: {}", msg), theme.error),
        BenchStatus::Cancelled => (String::from("status: cancelled"), theme.warning),
    };
    let status_line = fit_fields(
        &[Field {
            label: "",
            value: &status_text,
        }],
        max_cols as usize,
    );
    draw_text(
        canvas,
        layout,
        (x, y),
        max_cols,
        &status_line,
        status_fg,
        theme.background,
    );
    y = y.saturating_add(fh);

    // Button row.
    let btn_h = layout.min_touch.max(fh);
    let buttons = [
        (
            "Run",
            HitAction::BenchRun,
            app.is_model_ready() && !running && !app.engine_active,
        ),
        ("Cancel", HitAction::BenchCancel, running),
        (
            "View Results",
            HitAction::BenchView,
            app.is_model_ready() && has_result,
        ),
        (
            "Export",
            HitAction::BenchExport,
            app.is_model_ready() && has_result,
        ),
    ];
    let gap = layout.font_w / 2;
    let total_gap = gap.saturating_mul((buttons.len() as u32).saturating_sub(1));
    let bw = (content
        .w
        .saturating_sub(pad.saturating_mul(2))
        .saturating_sub(total_gap)
        / buttons.len() as u32)
        .max(1);
    for (i, (label, action, enabled)) in buttons.iter().enumerate() {
        let rect = Rect {
            x: x.saturating_add((bw + gap).saturating_mul(i as u32)),
            y,
            w: bw,
            h: btn_h.min(content.y.saturating_add(content.h).saturating_sub(y)),
        };
        let active = match action {
            HitAction::BenchView => app.bench_show_results,
            _ => false,
        };
        draw_button_clipped(canvas, layout, rect, label, active, *enabled);
        app.hit(rect, *action);
    }
    y = y.saturating_add(btn_h);

    // Progress bar while running.
    if let BenchStatus::Running {
        completed, total, ..
    } = &app.bench_status
    {
        let total = *total;
        let completed = *completed;
        let bar_h = (fh / 4).max(4);
        let bar = Rect {
            x,
            y: y.saturating_add(bar_h / 2),
            w: content.w.saturating_sub(pad.saturating_mul(2)),
            h: bar_h,
        };
        if bar.y.saturating_add(bar.h) <= content.y.saturating_add(content.h) {
            let _ =
                crate::widgets::progress_bar(canvas, bar, completed as u64, total as u64, &theme);
        }
        y = y.saturating_add(bar_h + 2);
    }

    // Export notice (verbatim status text from ResultSink).
    if let Some(notice) = &app.bench_notice {
        let line = format!("export result: {}", notice);
        let clipped = fit_fields(
            &[Field {
                label: "",
                value: &line,
            }],
            max_cols as usize,
        );
        draw_text(
            canvas,
            layout,
            (x, y),
            max_cols,
            &clipped,
            theme.text_dim,
            theme.background,
        );
        y = y.saturating_add(fh);
    }

    let body_top = y.saturating_add(fh / 4);
    let body_bottom = content.y.saturating_add(content.h);
    if body_top >= body_bottom {
        return;
    }
    if app.bench_show_results {
        let body = Rect {
            x: 0,
            y: body_top,
            w: content.w,
            h: body_bottom.saturating_sub(body_top),
        };
        let lines = result_lines(app);
        let scroll = draw_text_block(
            canvas,
            layout,
            body,
            &lines,
            app.bench_scroll,
            theme.text,
            theme.background,
        );
        app.bench_scroll = scroll;
    } else {
        let body = Rect {
            x: 0,
            y: body_top,
            w: content.w,
            h: body_bottom.saturating_sub(body_top),
        };
        render_rows(app, canvas, layout, body);
    }
}
