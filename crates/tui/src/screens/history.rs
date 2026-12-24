//! The saved chats: tap one to open it, Delete twice to remove it.

use super::{draw_button_clipped, draw_text, ellipsize, Layout};
use crate::app::{App, HitAction, Screen};
use crate::render::Canvas;
use alloc::format;
use alloc::string::String;
use platform_api::Rect;

fn row_height(layout: &Layout) -> u32 {
    let text = layout.font_h.saturating_mul(5) / 2;
    layout.min_touch.max(text).max(1)
}

/// Rows of the list that are fully or partly in sight.
fn list_rect(layout: &Layout) -> Rect {
    let content = layout.content_rect();
    let head = row_height(layout).min(content.h);
    Rect {
        y: content.y.saturating_add(head),
        h: content.h - head,
        ..content
    }
}

/// The furthest the list of `chats` scrolls, in rows.
pub(crate) fn max_scroll(layout: &Layout, chats: usize) -> usize {
    chats.saturating_sub((list_rect(layout).h / row_height(layout)).max(1) as usize)
}

pub fn render(app: &mut App, canvas: &mut Canvas, layout: &Layout) {
    let theme = layout.theme;
    let content = layout.content_rect();
    let row_h = row_height(layout);
    let pad = layout.font_w / 2;
    let button_w = layout
        .font_w
        .saturating_mul(8)
        .max(layout.min_touch)
        .min(content.w / 3);
    let text_cols =
        |w: u32| (w.saturating_sub(pad.saturating_mul(2)) / layout.font_w.max(1)) as usize;

    let head = Rect {
        h: row_h.min(content.h),
        ..content
    };
    canvas.fill_rect(head, theme.surface);
    let back = Rect {
        x: head.x.saturating_add(head.w - button_w),
        w: button_w,
        ..head
    };
    let title = match app.history_notice() {
        Some(notice) => String::from(notice),
        None if app.chats().is_empty() => String::from("No saved chats yet"),
        None => format!(
            "{} of {} chats{}",
            app.chats().len(),
            persist::Quotas::default().conversation_files,
            if app.chats_are_volatile() {
                ", kept until restart"
            } else {
                ""
            }
        ),
    };
    let cols = text_cols(head.w - button_w);
    let y = head
        .y
        .saturating_add(head.h.saturating_sub(layout.font_h) / 2);
    let color = if app.history_notice().is_some() {
        theme.warning
    } else {
        theme.text
    };
    draw_text(
        canvas,
        layout,
        (head.x.saturating_add(pad), y),
        cols as u32,
        &ellipsize(&title, cols),
        color,
        theme.surface,
    );
    draw_button_clipped(canvas, layout, back, "Back", false, true);
    app.hit(back, HitAction::Navigate(Screen::Chat));

    let list = list_rect(layout);
    let first = app
        .history_scroll
        .min(max_scroll(layout, app.chats().len()));
    let armed = app.confirm.armed().map(|armed| armed.rect);
    for slot in 0..list.h.div_ceil(row_h) {
        let Some(chat) = app.chats().get(first + slot as usize) else {
            break;
        };
        let y = list.y.saturating_add(slot * row_h);
        let row = Rect {
            y,
            h: row_h.min(list.y.saturating_add(list.h) - y),
            ..list
        };
        let id = chat.id;
        let open = app.current_conversation_id() == Some(id);
        let bg = if open {
            theme.user_band()
        } else {
            theme.background
        };
        canvas.fill_rect(row, bg);
        let line = Rect {
            y: row.y.saturating_add(row.h - 1),
            h: 1,
            ..row
        };
        canvas.fill_rect(line, theme.border);
        let text_w = row.w - button_w;
        let cols = text_cols(text_w);
        let plural = if chat.messages == 1 { "" } else { "s" };
        let about = format!(
            "{} message{plural}  {}{}",
            chat.messages,
            chat.model_id,
            if open { "  (open)" } else { "" }
        );
        let top = row.y + row_h.saturating_sub(layout.font_h.saturating_mul(2)) / 2;
        for (i, (text, fg)) in [(chat.title.as_str(), theme.text), (&about, theme.text_dim)]
            .into_iter()
            .enumerate()
        {
            let y = top.saturating_add(i as u32 * layout.font_h);
            if y.saturating_add(layout.font_h) <= row.y.saturating_add(row.h) {
                let at = (row.x.saturating_add(pad), y);
                draw_text(
                    canvas,
                    layout,
                    at,
                    cols as u32,
                    &ellipsize(text, cols),
                    fg,
                    bg,
                );
            }
        }
        app.hit(Rect { w: text_w, ..row }, HitAction::HistoryOpen(id));
        // Half a button would be easy to hit by mistake.
        if row.h == row_h {
            let delete = Rect {
                x: row.x.saturating_add(text_w),
                w: button_w,
                ..row
            };
            let sure = armed == Some(delete);
            let label = if sure { "Sure?" } else { "Delete" };
            draw_button_clipped(canvas, layout, delete, label, sure, true);
            app.hit(delete, HitAction::HistoryDelete(id));
        }
    }
}
