//! Storage sub-screen: disk present/absent, capacity/read-only, per-category
//! persisted usage and quotas from `crates/persist`, and confirmed clear
//! history/log actions (conversations are never deleted here).

use super::{
    draw_button_clipped, draw_text, draw_text_block, fit_fields, format_bytes, format_opt_bytes,
    Field, Layout,
};
use crate::app::{App, HitAction};
use crate::render::Canvas;
use crate::storage::StorageSnapshot;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use platform_api::Rect;

const ACTIONS: [(&str, HitAction); 3] = [
    ("Refresh", HitAction::StorageRefresh),
    ("Clear hist", HitAction::StorageClearHistory),
    ("Clear logs", HitAction::StorageClearLogs),
];

fn snapshot_lines(snapshot: &StorageSnapshot) -> Vec<String> {
    let q = &snapshot.quotas;
    let mut lines = Vec::new();
    if !snapshot.present {
        lines.push(String::from("disk: no storage"));
        lines.push(String::from(
            "no storage available on this platform (embedded model only)",
        ));
        return lines;
    }
    lines.push(format!(
        "total: {}  free: {}  read-only: {}",
        format_opt_bytes(snapshot.total_bytes),
        format_opt_bytes(snapshot.free_bytes),
        if snapshot.read_only { "yes" } else { "no" }
    ));
    lines.push(String::from("usage / quotas (crates/persist):"));
    lines.push(format!(
        "settings: {} / {}",
        format_bytes(snapshot.settings_bytes),
        format_bytes(q.settings_bytes as u64)
    ));
    lines.push(format!(
        "prefs: {} / {}",
        format_bytes(snapshot.prefs_bytes),
        format_bytes(q.prefs_bytes as u64)
    ));
    lines.push(format!(
        "model selection: {} / {}",
        format_bytes(snapshot.model_bytes),
        format_bytes(q.model_bytes as u64)
    ));
    lines.push(format!(
        "conversations: {} files, {} / {} files, {} each, {} total",
        snapshot.conversations.files,
        format_bytes(snapshot.conversations.bytes),
        q.conversation_files,
        format_bytes(q.conversation_bytes as u64),
        format_bytes(q.conversations_total_bytes as u64)
    ));
    lines.push(format!(
        "benchmark history: {} files, {} / {} files, {} total",
        snapshot.benchmarks.files,
        format_bytes(snapshot.benchmarks.bytes),
        q.benchmark_files,
        format_bytes(q.benchmarks_total_bytes as u64)
    ));
    lines.push(format!(
        "logs: {} files, {} / {} segments, {} each",
        snapshot.logs.files,
        format_bytes(snapshot.logs.bytes),
        q.log_segments,
        format_bytes(q.log_segment_bytes as u64)
    ));
    lines.push(format!(
        "quarantine: {} files, {} / {} files, {} total",
        snapshot.quarantine.files,
        format_bytes(snapshot.quarantine.bytes),
        q.quarantine_files,
        format_bytes(q.quarantine_bytes as u64)
    ));
    lines.push(String::from(
        "conversations are never deleted by clear actions; only history/logs",
    ));
    lines
}

/// Renders the Storage sub-screen inside the System body rectangle.
pub fn render(app: &mut App, canvas: &mut Canvas, layout: &Layout, body: Rect) {
    if body.w == 0 || body.h == 0 {
        return;
    }
    let theme = layout.theme;
    let fh = layout.font_h.max(1);
    let pad = layout.font_w / 2;
    let cols = (body.w.saturating_sub(pad.saturating_mul(2)) / layout.font_w.max(1)).max(1);
    let banner_h = fh.saturating_mul(2).min(body.h);
    let control_h = layout
        .min_touch
        .max(fh)
        .min(body.h.saturating_sub(banner_h));
    let content_y = body.y.saturating_add(banner_h);
    let control_y = body.y.saturating_add(body.h).saturating_sub(control_h);
    let content = Rect {
        x: body.x,
        y: content_y,
        w: body.w,
        h: control_y.saturating_sub(content_y),
    };

    let disk = match app.storage_snapshot.as_ref() {
        Some(snapshot) if snapshot.present && app.chats_are_volatile() => "memory only",
        Some(snapshot) if snapshot.present => "present",
        Some(_) => "no storage",
        None => "no storage",
    };
    let header = format!("STORAGE  disk={}", disk);
    draw_text(
        canvas,
        layout,
        (body.x.saturating_add(pad), body.y),
        cols,
        &super::ellipsize(&header, cols as usize),
        theme.accent,
        theme.background,
    );
    let (notice, notice_fg) = if let Some(err) = app.storage_error.as_deref() {
        (String::from(err), theme.error)
    } else if let Some(notice) = app.storage_notice.as_deref() {
        (String::from(notice), theme.accent)
    } else if app.storage_snapshot.is_none() {
        (
            String::from("no storage: disk absent or unavailable; nothing to manage"),
            theme.warning,
        )
    } else {
        (
            String::from(if app.chats_are_volatile() {
                "kept in memory until restart; the phone's storage is never written"
            } else {
                "usage is measured from the mounted FAT32 store; quotas from persist"
            }),
            theme.text_dim,
        )
    };
    let notice_line = fit_fields(
        &[Field {
            label: "",
            value: &notice,
        }],
        cols as usize,
    );
    draw_text(
        canvas,
        layout,
        (body.x.saturating_add(pad), body.y.saturating_add(fh)),
        cols,
        &notice_line,
        notice_fg,
        theme.background,
    );

    let lines = match app.storage_snapshot.as_ref() {
        Some(snapshot) => snapshot_lines(snapshot),
        None => alloc::vec![
            String::from("disk: no storage"),
            String::from("no storage available on this platform (embedded model only)"),
        ],
    };
    let _ = draw_text_block(
        canvas,
        layout,
        content,
        &lines,
        0,
        theme.text,
        theme.background,
    );

    let n = ACTIONS.len() as u32;
    let gap = layout.font_w / 2;
    let btn_w = body
        .w
        .saturating_sub(pad.saturating_mul(2))
        .saturating_sub(gap.saturating_mul(n.saturating_sub(1)))
        / n.max(1);
    let has_storage = app
        .storage_snapshot
        .as_ref()
        .is_some_and(|snapshot| snapshot.present);
    for (i, (label, action)) in ACTIONS.iter().enumerate() {
        let x = body
            .x
            .saturating_add(pad)
            .saturating_add((btn_w + gap).saturating_mul(i as u32));
        let rect = Rect {
            x,
            y: control_y,
            w: btn_w.max(1),
            h: control_h.max(1),
        };
        let clear = matches!(
            action,
            HitAction::StorageClearHistory | HitAction::StorageClearLogs
        );
        let armed = clear && app.confirm.is_armed_for(rect, app.now_ns);
        let shown = if armed { "OK?" } else { *label };
        let enabled = match action {
            HitAction::StorageRefresh => true,
            _ => has_storage,
        };
        draw_button_clipped(canvas, layout, rect, shown, armed, enabled);
        app.hit(rect, *action);
    }
}
