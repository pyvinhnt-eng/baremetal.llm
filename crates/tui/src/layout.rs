//! Pure responsive layout planning for the Phase 14 TUI.
//!
//! OWNER: Agent A. This module performs no drawing and holds no state: it maps
//! an actual framebuffer pixel size, a text cell size (font scale) and the
//! platform minimum touch target to a [`LayoutPlan`] of disjoint
//! [`Rect`]s. Nothing here depends on a fixed device resolution.
//!
//! Geometry contract:
//! * every rect lies inside `screen` (`x + w <= width`, `y + h <= height`);
//! * non-empty rects never overlap each other or the navigation items;
//! * a zero-width or zero-height rect means "region not shown" (collapsed
//!   telemetry, hidden keyboard, no split perf pane);
//! * navigation items and the composer are at least
//!   `min_touch_target_px` tall (and navigation items at least that wide)
//!   whenever the screen has room for them; degenerate screens clamp instead
//!   of panicking or drawing outside the screen.
//!
//! Layout priorities on very small screens are status, navigation, composer,
//! keyboard (if requested), then the remaining content region. The virtual
//! keyboard is omitted when `physical_keyboard` is set or
//! `keyboard_visible` is false, including in landscape.

use platform_api::Rect;

/// Number of persistent bottom navigation tabs.
pub const NAV_TAB_COUNT: usize = 4;
/// Persistent navigation tabs in display order.
pub const NAV_TABS: [NavTab; NAV_TAB_COUNT] = [
    NavTab::Chat,
    NavTab::Benchmark,
    NavTab::System,
    NavTab::Config,
];
/// Rows in the virtual keyboard (Agent F's QWERTY layout).
pub const KEYBOARD_ROWS: u32 = 4;
/// Keyboard band height in units of `max(min_touch, cell_h)`. Five units cover
/// four key rows plus the keyboard's inter-row gaps and margins.
const KEYBOARD_BAND_UNITS: u32 = 5;
/// Compact performance overview strip height, in text rows.
const PERF_STRIP_ROWS: u32 = 2;
/// Preferred expanded telemetry panel height, in text rows.
const TELEMETRY_ROWS: u32 = 10;
/// Conversation rows kept in sight above the buttons and a long prompt.
const CONVERSATION_MIN_ROWS: u32 = 4;
/// Minimum conversation reserve, in text rows, when telemetry is expanded.
const TELEMETRY_CONVERSATION_RESERVE_ROWS: u32 = 2;
/// The split-pane performance monitor takes 2/5 of the width in landscape.
const SPLIT_RIGHT_NUM: u64 = 2;
const SPLIT_RIGHT_DEN: u64 = 5;

/// Screen orientation derived from pixel dimensions (square is portrait).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Orientation {
    Portrait,
    Landscape,
}

impl Orientation {
    /// Orientation is decided by the actual framebuffer dimensions only.
    pub const fn of(width: u32, height: u32) -> Self {
        if width > height {
            Self::Landscape
        } else {
            Self::Portrait
        }
    }
}

/// Persistent bottom navigation entries (Home is folded into System and
/// Diagnostics is folded into System/Config).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavTab {
    Chat,
    Benchmark,
    System,
    Config,
}

impl NavTab {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Chat => "Chat",
            Self::Benchmark => "Benchmark",
            Self::System => "System",
            Self::Config => "Config",
        }
    }

    pub const fn index(self) -> usize {
        match self {
            Self::Chat => 0,
            Self::Benchmark => 1,
            Self::System => 2,
            Self::Config => 3,
        }
    }
}

/// Inputs to [`compute_layout`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LayoutRequest {
    /// Actual framebuffer width in pixels.
    pub width: u32,
    /// Actual framebuffer height in pixels.
    pub height: u32,
    /// Text cell width in pixels for the active font scale (0 is treated as 1).
    pub cell_w: u32,
    /// Text cell height in pixels for the active font scale (0 is treated as 1).
    pub cell_h: u32,
    /// Platform minimum touch target in pixels (Agent F's
    /// `min_touch_target_px`).
    pub min_touch_target_px: u32,
    /// Whether the collapsible telemetry panel is open.
    pub telemetry_expanded: bool,
    /// Landscape-only optional split pane (chat | performance monitor).
    pub split_pane: bool,
    /// Whether the virtual keyboard is requested (composer focused).
    pub keyboard_visible: bool,
    /// Text lines of the prompt, for the height of the composer.
    pub composer_rows: u32,
    /// True when the physical keyboard is active; forces the virtual keyboard
    /// hidden regardless of `keyboard_visible`.
    pub physical_keyboard: bool,
}

impl LayoutRequest {
    /// Builds a request with sensible defaults: portrait/landscape auto,
    /// split pane enabled in landscape, telemetry collapsed and no keyboard.
    pub const fn new(
        width: u32,
        height: u32,
        cell_w: u32,
        cell_h: u32,
        min_touch_target_px: u32,
    ) -> Self {
        let landscape = matches!(Orientation::of(width, height), Orientation::Landscape);
        Self {
            width,
            height,
            cell_w,
            cell_h,
            min_touch_target_px,
            telemetry_expanded: false,
            split_pane: landscape,
            keyboard_visible: false,
            composer_rows: 1,
            physical_keyboard: false,
        }
    }

    pub const fn with_telemetry(mut self, expanded: bool) -> Self {
        self.telemetry_expanded = expanded;
        self
    }

    pub const fn with_split_pane(mut self, split: bool) -> Self {
        self.split_pane = split;
        self
    }

    pub const fn with_keyboard(mut self, visible: bool) -> Self {
        self.keyboard_visible = visible;
        self
    }

    pub const fn with_physical_keyboard(mut self, physical: bool) -> Self {
        self.physical_keyboard = physical;
        self
    }
}

/// Computed screen regions. Every rect is in framebuffer pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LayoutPlan {
    /// Whole screen.
    pub screen: Rect,
    pub orientation: Orientation,
    /// True when the landscape split pane is active.
    pub split_pane: bool,
    /// Top status strip (device, backend, rates, memory, temperature, clock).
    pub status: Rect,
    /// Persistent bottom navigation band.
    pub nav: Rect,
    /// Individual navigation tab hit rectangles.
    pub nav_items: [Rect; NAV_TAB_COUNT],
    /// Compact performance overview strip inside the chat column.
    pub perf_strip: Rect,
    /// Conversation / transcript viewport.
    pub conversation: Rect,
    /// Collapsible telemetry panel (zero height when collapsed).
    pub telemetry: Rect,
    /// Prompt composer / input line.
    pub composer: Rect,
    /// Row of chat buttons above the composer. Zero height in landscape and
    /// on short screens, where the composer holds them.
    pub toolbar: Rect,
    /// Virtual keyboard area (zero height when hidden).
    pub keyboard: Rect,
    /// Landscape split-pane performance monitor (zero size otherwise).
    pub perf_panel: Rect,
}

impl LayoutPlan {
    /// Returns the hit rectangle for `tab`.
    pub const fn nav_item(&self, tab: NavTab) -> Rect {
        self.nav_items[tab.index()]
    }

    pub const fn keyboard_shown(&self) -> bool {
        self.keyboard.w > 0 && self.keyboard.h > 0
    }

    pub const fn telemetry_shown(&self) -> bool {
        self.telemetry.w > 0 && self.telemetry.h > 0
    }

    pub const fn has_split_pane(&self) -> bool {
        self.perf_panel.w > 0 && self.perf_panel.h > 0
    }

    /// All primary regions in a fixed order, excluding the whole screen and
    /// the individual navigation items.
    pub const fn regions(&self) -> [Rect; 9] {
        [
            self.status,
            self.nav,
            self.perf_strip,
            self.conversation,
            self.telemetry,
            self.composer,
            self.toolbar,
            self.keyboard,
            self.perf_panel,
        ]
    }
}

fn zero_rect(x: u32, y: u32, w: u32, h: u32) -> Rect {
    Rect { x, y, w, h }
}

fn split_horizontal(rect: Rect, parts: usize) -> [Rect; NAV_TAB_COUNT] {
    let mut out = [Rect::default(); NAV_TAB_COUNT];
    let parts_u64 = parts as u64;
    for (i, slot) in out.iter_mut().enumerate() {
        if i >= parts {
            *slot = zero_rect(rect.x, rect.y, 0, 0);
            continue;
        }
        let x0 = ((rect.x as u64).saturating_mul(parts_u64)
            + (rect.w as u64).saturating_mul(i as u64))
            / parts_u64;
        let x1 = ((rect.x as u64).saturating_mul(parts_u64)
            + (rect.w as u64).saturating_mul((i + 1) as u64))
            / parts_u64;
        *slot = zero_rect(x0 as u32, rect.y, (x1.saturating_sub(x0)) as u32, rect.h);
    }
    out
}

/// Computes the responsive layout plan. Pure, bounded and allocation-free.
pub fn compute_layout(req: &LayoutRequest) -> LayoutPlan {
    let width = req.width;
    let height = req.height;
    let cell_w = req.cell_w.max(1);
    let cell_h = req.cell_h.max(1);
    let min_touch = req.min_touch_target_px;
    let orientation = Orientation::of(width, height);
    let screen = zero_rect(0, 0, width, height);

    // Vertical stack (top to bottom): status | content | composer | keyboard
    // | nav. `content` is the middle area between status and composer; in
    // split-pane mode the left column holds conversation + composer while the
    // right performance monitor spans content + composer height.
    let status_h = cell_h.min(height);
    let status = zero_rect(0, 0, width, status_h);

    let nav_desired = min_touch.max(cell_h);
    let nav_h = nav_desired.min(height.saturating_sub(status_h));
    let nav_y = height - nav_h;
    let nav = zero_rect(0, nav_y, width, nav_h);
    let nav_items = split_horizontal(nav, NAV_TAB_COUNT);

    let composer_desired = min_touch.max(cell_h);
    let show_keyboard = req.keyboard_visible && !req.physical_keyboard;

    let after_status = height.saturating_sub(status_h);
    let avail_after_nav = after_status.saturating_sub(nav_h);
    let keyboard_desired = if show_keyboard {
        KEYBOARD_BAND_UNITS.saturating_mul(composer_desired)
    } else {
        0
    };
    // Reserve the composer target before spending space on the keyboard.
    let keyboard_h = if show_keyboard {
        keyboard_desired
            .min(avail_after_nav.saturating_sub(composer_desired))
            .min(avail_after_nav)
    } else {
        0
    };
    let keyboard_y = nav_y - keyboard_h;
    let keyboard = zero_rect(0, keyboard_y, width, keyboard_h);

    let avail_after_keyboard = avail_after_nav.saturating_sub(keyboard_h);
    // Taller for a longer prompt, as long as some of the chat stays in sight.
    let chat_min = cell_h.saturating_mul(PERF_STRIP_ROWS + CONVERSATION_MIN_ROWS);
    let composer_grown = composer_desired
        .max(
            cell_h
                .saturating_mul(req.composer_rows)
                .saturating_add(cell_h / 2),
        )
        .min(avail_after_keyboard.saturating_sub(chat_min));
    let composer_h = composer_desired
        .min(avail_after_keyboard)
        .max(composer_grown);
    let composer_y = keyboard_y - composer_h;
    let content_y = status_h;
    let above_composer = composer_y.saturating_sub(content_y);
    let toolbar_h = if orientation == Orientation::Portrait
        && above_composer >= composer_desired.saturating_add(chat_min)
    {
        composer_desired
    } else {
        0
    };
    let toolbar = zero_rect(0, composer_y - toolbar_h, width, toolbar_h);
    let content_h = above_composer - toolbar_h;

    let min_pane = min_touch.max(cell_w).max(1);
    let can_split = orientation == Orientation::Landscape
        && req.split_pane
        && (width as u64) >= 2u64.saturating_mul(min_pane as u64)
        && content_h > 0;

    if can_split {
        let mut right_w =
            (((width as u64).saturating_mul(SPLIT_RIGHT_NUM)) / SPLIT_RIGHT_DEN) as u32;
        let max_right = width.saturating_sub(min_pane);
        right_w = right_w.max(min_pane).min(max_right);
        let left_w = width.saturating_sub(right_w);

        // Left column: compact perf strip | conversation | composer.
        let perf_h = cell_h.saturating_mul(PERF_STRIP_ROWS).min(content_h);
        let perf_strip = zero_rect(0, content_y, left_w, perf_h);
        let conversation_y = content_y + perf_h;
        let conversation_h = content_h - perf_h;
        let conversation = zero_rect(0, conversation_y, left_w, conversation_h);
        let composer = zero_rect(0, composer_y, left_w, composer_h);

        // Right column: performance monitor | telemetry panel (if expanded).
        let right_h = content_h.saturating_add(composer_h);
        let telemetry_max = {
            let reserve = cell_h
                .saturating_mul(TELEMETRY_CONVERSATION_RESERVE_ROWS)
                .max(right_h / 2);
            right_h.saturating_sub(reserve)
        };
        let telemetry_h = if req.telemetry_expanded {
            cell_h
                .saturating_mul(TELEMETRY_ROWS)
                .min(telemetry_max)
                .min(right_h)
        } else {
            0
        };
        let perf_panel_h = right_h - telemetry_h;
        let perf_panel = zero_rect(left_w, content_y, right_w, perf_panel_h);
        let telemetry = zero_rect(left_w, content_y + perf_panel_h, right_w, telemetry_h);

        LayoutPlan {
            screen,
            orientation,
            split_pane: true,
            status,
            nav,
            nav_items,
            perf_strip,
            conversation,
            telemetry,
            composer,
            toolbar,
            keyboard,
            perf_panel,
        }
    } else {
        // Single column: compact perf strip | conversation | telemetry |
        // composer.
        let perf_h = cell_h.saturating_mul(PERF_STRIP_ROWS).min(content_h);
        let perf_strip = zero_rect(0, content_y, width, perf_h);
        let after_perf_y = content_y + perf_h;
        let after_perf_h = content_h - perf_h;

        let telemetry_h = if req.telemetry_expanded {
            let desired = cell_h.saturating_mul(TELEMETRY_ROWS);
            let reserve = cell_h
                .saturating_mul(TELEMETRY_CONVERSATION_RESERVE_ROWS)
                .max(after_perf_h / 2);
            let max_allowed = after_perf_h.saturating_sub(reserve);
            desired.min(max_allowed).min(after_perf_h)
        } else {
            0
        };
        let conversation_h = after_perf_h - telemetry_h;
        let conversation = zero_rect(0, after_perf_y, width, conversation_h);
        let telemetry = zero_rect(0, after_perf_y + conversation_h, width, telemetry_h);
        let composer = zero_rect(0, composer_y, width, composer_h);
        let perf_panel = zero_rect(width, content_y, 0, 0);

        LayoutPlan {
            screen,
            orientation,
            split_pane: false,
            status,
            nav,
            nav_items,
            perf_strip,
            conversation,
            telemetry,
            composer,
            toolbar,
            keyboard,
            perf_panel,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect_inside(inner: Rect, outer: Rect) -> bool {
        let outer_x2 = outer.x.checked_add(outer.w);
        let outer_y2 = outer.y.checked_add(outer.h);
        inner.x >= outer.x
            && inner.y >= outer.y
            && inner
                .x
                .checked_add(inner.w)
                .is_some_and(|v| Some(v) <= outer_x2)
            && inner
                .y
                .checked_add(inner.h)
                .is_some_and(|v| Some(v) <= outer_y2)
    }

    fn overlap(a: Rect, b: Rect) -> bool {
        if a.w == 0 || a.h == 0 || b.w == 0 || b.h == 0 {
            return false;
        }
        let ax2 = a.x + a.w;
        let ay2 = a.y + a.h;
        let bx2 = b.x + b.w;
        let by2 = b.y + b.h;
        a.x < bx2 && b.x < ax2 && a.y < by2 && b.y < ay2
    }

    fn check_plan(plan: &LayoutPlan, width: u32, height: u32) {
        let screen = Rect {
            x: 0,
            y: 0,
            w: width,
            h: height,
        };
        let mut regions = alloc::vec::Vec::new();
        for r in plan.regions() {
            assert!(
                rect_inside(r, screen),
                "rect {r:?} outside {width}x{height}"
            );
            regions.push(r);
        }
        for i in 0..regions.len() {
            for j in (i + 1)..regions.len() {
                assert!(
                    !overlap(regions[i], regions[j]),
                    "overlap {:?} vs {:?} at {width}x{height}",
                    regions[i],
                    regions[j]
                );
            }
        }
        // Navigation items partition the nav band: they must stay inside it,
        // may not overlap each other, and may not overlap any other region.
        let mut items = alloc::vec::Vec::new();
        for r in plan.nav_items {
            assert!(rect_inside(r, screen), "nav item {r:?} outside screen");
            assert!(rect_inside(r, plan.nav), "nav item {r:?} outside nav band");
            for other in regions.iter().filter(|&&o| o != plan.nav) {
                assert!(
                    !overlap(r, *other),
                    "nav item {r:?} overlaps region {other:?} at {width}x{height}"
                );
            }
            for other in &items {
                assert!(
                    !overlap(r, *other),
                    "nav items overlap {:?} vs {:?} at {width}x{height}",
                    r,
                    other
                );
            }
            items.push(r);
        }
        assert_eq!(plan.screen, screen);
        assert_eq!(plan.orientation, Orientation::of(width, height));
    }

    fn check_touch_targets(plan: &LayoutPlan, min_touch: u32) {
        for tab in NAV_TABS {
            let r = plan.nav_item(tab);
            assert!(
                r.h >= min_touch && r.w >= min_touch,
                "nav {tab:?} {r:?} below {min_touch}px"
            );
        }
        assert!(
            plan.composer.h >= min_touch,
            "composer {:?} below {min_touch}px",
            plan.composer
        );
        if plan.keyboard_shown() {
            assert!(
                plan.keyboard.h >= min_touch,
                "keyboard band {:?} below {min_touch}px",
                plan.keyboard
            );
        }
        if plan.telemetry_shown() {
            assert!(
                plan.telemetry.h >= min_touch,
                "telemetry panel {:?} below {min_touch}px",
                plan.telemetry
            );
        }
    }

    fn plan_for(width: u32, height: u32, cell_w: u32, cell_h: u32, min: u32) -> LayoutPlan {
        compute_layout(&LayoutRequest::new(width, height, cell_w, cell_h, min))
    }

    #[test]
    fn narrow_320x480() {
        let plan = plan_for(320, 480, 8, 16, 48);
        check_plan(&plan, 320, 480);
        check_touch_targets(&plan, 48);
        assert_eq!(plan.orientation, Orientation::Portrait);
        assert!(!plan.split_pane);
        assert!(plan.conversation.h > plan.telemetry.h.max(plan.perf_strip.h));
        assert_eq!(plan.status.y, 0);
        assert_eq!(plan.nav.y + plan.nav.h, 480);
        assert_eq!(plan.nav.w, 320);
        assert_eq!(plan.nav_items[0].x, 0);
        assert_eq!(
            plan.nav_items[NAV_TAB_COUNT - 1].x + plan.nav_items[NAV_TAB_COUNT - 1].w,
            320
        );
        assert!(plan.nav_items[0].w >= 48);
    }

    #[test]
    fn standard_1024x768() {
        // 1024x768 is landscape; check the single-column fallback and the
        // default split pane.
        let plan =
            compute_layout(&LayoutRequest::new(1024, 768, 16, 32, 48).with_split_pane(false));
        check_plan(&plan, 1024, 768);
        check_touch_targets(&plan, 48);
        assert_eq!(plan.orientation, Orientation::Landscape);
        assert!(!plan.split_pane);
        assert!(plan.conversation.h > 0);
        assert_eq!(plan.composer.y + plan.composer.h, plan.nav.y);
        assert!(!plan.keyboard_shown());
        assert!(!plan.telemetry_shown());
        assert_eq!(plan.conversation.w, 1024);

        let expanded = compute_layout(
            &LayoutRequest::new(1024, 768, 16, 32, 48)
                .with_split_pane(false)
                .with_telemetry(true),
        );
        check_plan(&expanded, 1024, 768);
        check_touch_targets(&expanded, 48);
        assert!(expanded.telemetry_shown());
        assert!(expanded.composer.h >= 48);
        assert!(expanded.telemetry.y >= expanded.conversation.y + expanded.conversation.h);
        assert_eq!(
            expanded.telemetry.y + expanded.telemetry.h,
            expanded.composer.y
        );

        let split = plan_for(1024, 768, 16, 32, 48);
        check_plan(&split, 1024, 768);
        check_touch_targets(&split, 48);
        assert!(split.split_pane);
        assert!(split.has_split_pane());
        assert!(split.conversation.h > 0 && split.perf_panel.h > 0);
    }

    #[test]
    fn portrait_1080x2400() {
        let plan = plan_for(1080, 2400, 16, 32, 48);
        check_plan(&plan, 1080, 2400);
        check_touch_targets(&plan, 48);
        assert_eq!(plan.orientation, Orientation::Portrait);
        assert!(plan.conversation.w == 1080);
        assert!(plan.conversation.h > 1000);
        assert_eq!(plan.telemetry.h, 0);
        assert_eq!(plan.keyboard.h, 0);

        let keyboard = compute_layout(
            &LayoutRequest::new(1080, 2400, 16, 32, 48)
                .with_keyboard(true)
                .with_telemetry(true),
        );
        check_plan(&keyboard, 1080, 2400);
        check_touch_targets(&keyboard, 48);
        assert!(keyboard.keyboard_shown());
        assert!(keyboard.keyboard.y + keyboard.keyboard.h == keyboard.nav.y);
        assert!(keyboard.composer.y + keyboard.composer.h == keyboard.keyboard.y);
        assert!(keyboard.telemetry_shown());
        assert!(keyboard.conversation.h > 1000);
        assert!(keyboard.keyboard.h >= 48);
    }

    #[test]
    fn landscape_2400x1080_split_and_single() {
        let split = plan_for(2400, 1080, 16, 32, 48);
        check_plan(&split, 2400, 1080);
        check_touch_targets(&split, 48);
        assert_eq!(split.orientation, Orientation::Landscape);
        assert!(split.split_pane);
        assert!(split.has_split_pane());
        assert!(split.perf_panel.x == split.conversation.x + split.conversation.w);
        assert_eq!(split.perf_panel.x + split.perf_panel.w, 2400);
        assert!(split.conversation.w > split.perf_panel.w);
        assert_eq!(split.composer.w, split.conversation.w);
        assert_eq!(split.nav.w, 2400);
        assert!(!split.keyboard_shown());

        let expanded =
            compute_layout(&LayoutRequest::new(2400, 1080, 16, 32, 48).with_telemetry(true));
        check_plan(&expanded, 2400, 1080);
        check_touch_targets(&expanded, 48);
        assert!(expanded.telemetry_shown());
        assert_eq!(expanded.perf_panel.x, expanded.telemetry.x);
        assert_eq!(
            expanded.perf_panel.y + expanded.perf_panel.h,
            expanded.telemetry.y
        );

        let single =
            compute_layout(&LayoutRequest::new(2400, 1080, 16, 32, 48).with_split_pane(false));
        check_plan(&single, 2400, 1080);
        check_touch_targets(&single, 48);
        assert!(!single.split_pane);
        assert!(!single.has_split_pane());
        assert_eq!(single.conversation.w, 2400);
        assert_eq!(single.composer.w, 2400);
    }

    #[test]
    fn portrait_never_splits_even_if_requested() {
        let plan =
            compute_layout(&LayoutRequest::new(1080, 2400, 16, 32, 48).with_split_pane(true));
        check_plan(&plan, 1080, 2400);
        assert!(!plan.split_pane);
        assert!(!plan.has_split_pane());
    }

    #[test]
    fn keyboard_hidden_when_dismissed_or_physical() {
        let dismissed =
            compute_layout(&LayoutRequest::new(320, 480, 8, 16, 48).with_keyboard(false));
        check_plan(&dismissed, 320, 480);
        assert!(!dismissed.keyboard_shown());

        let visible = compute_layout(&LayoutRequest::new(320, 480, 8, 16, 48).with_keyboard(true));
        check_plan(&visible, 320, 480);
        assert!(visible.keyboard_shown());
        check_touch_targets(&visible, 48);
        assert_eq!(visible.keyboard.y + visible.keyboard.h, visible.nav.y);

        let physical = compute_layout(
            &LayoutRequest::new(2400, 1080, 16, 32, 48)
                .with_keyboard(true)
                .with_physical_keyboard(true),
        );
        check_plan(&physical, 2400, 1080);
        assert!(!physical.keyboard_shown());

        // Landscape virtual keyboard is shown only when explicitly requested
        // and no physical keyboard is active.
        let landscape =
            compute_layout(&LayoutRequest::new(2400, 1080, 16, 32, 48).with_keyboard(true));
        check_plan(&landscape, 2400, 1080);
        assert!(landscape.keyboard_shown());
        check_touch_targets(&landscape, 48);
        assert_eq!(landscape.keyboard.w, 2400);
    }

    #[test]
    fn degenerate_sizes_never_panic_overlap_or_escape() {
        let sizes = [
            (0u32, 0u32),
            (1, 1),
            (1, 100),
            (100, 1),
            (8, 8),
            (16, 16),
            (32, 32),
            (40, 40),
            (64, 48),
            (100, 50),
            (240, 120),
            (320, 200),
            (320, 480),
            (480, 320),
            (1024, 768),
            (2400, 1080),
            (1080, 2400),
            (u32::MAX, 1),
            (1, u32::MAX),
        ];
        for &(w, h) in &sizes {
            for &(cw, ch) in &[(0u32, 0u32), (1, 1), (8, 16), (16, 32)] {
                for &min in &[0u32, 1, 24, 48, 96] {
                    for &kb in &[false, true] {
                        for &split in &[false, true] {
                            for &tel in &[false, true] {
                                for &phys in &[false, true] {
                                    let req = LayoutRequest {
                                        width: w,
                                        height: h,
                                        cell_w: cw,
                                        cell_h: ch,
                                        min_touch_target_px: min,
                                        telemetry_expanded: tel,
                                        split_pane: split,
                                        keyboard_visible: kb,
                                        composer_rows: if split { 4 } else { 1 },
                                        physical_keyboard: phys,
                                    };
                                    let plan = compute_layout(&req);
                                    check_plan(&plan, w, h);
                                    if phys {
                                        assert!(!plan.keyboard_shown());
                                    }
                                    if w <= 1024 && h <= 768 {
                                        // On tiny layouts regions may be
                                        // clamped to zero, but no zero-size
                                        // rect may claim to be "shown".
                                        if plan.telemetry.h == 0 {
                                            assert!(!plan.telemetry_shown());
                                        }
                                        if plan.keyboard.h == 0 {
                                            assert!(!plan.keyboard_shown());
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn touch_targets_hold_when_screen_has_room() {
        let cases = [
            (320u32, 480u32, 8u32, 16u32, 48u32),
            (1024, 768, 16, 32, 48),
            (1080, 2400, 16, 32, 48),
            (2400, 1080, 16, 32, 48),
            (800, 1280, 16, 32, 56),
        ];
        for &(w, h, cw, ch, min) in &cases {
            for &kb in &[false, true] {
                for &split in &[false, true] {
                    let req = LayoutRequest::new(w, h, cw, ch, min)
                        .with_keyboard(kb)
                        .with_split_pane(split)
                        .with_telemetry(true);
                    let plan = compute_layout(&req);
                    check_plan(&plan, w, h);
                    check_touch_targets(&plan, min);
                }
            }
        }
    }

    #[test]
    fn geometry_scales_from_pixels_not_fixed_coordinates() {
        // Doubling both screen and cell/min-target dimensions doubles the
        // layout rects (no embedded device resolution).
        let small = plan_for(1200, 540, 8, 16, 24);
        let large = plan_for(2400, 1080, 16, 32, 48);
        let double = |r: Rect| Rect {
            x: r.x * 2,
            y: r.y * 2,
            w: r.w * 2,
            h: r.h * 2,
        };
        for (a, b) in [
            (small.status, large.status),
            (small.nav, large.nav),
            (small.conversation, large.conversation),
            (small.composer, large.composer),
            (small.perf_strip, large.perf_strip),
            (small.perf_panel, large.perf_panel),
        ] {
            assert_eq!(double(a), b);
        }
    }
}
