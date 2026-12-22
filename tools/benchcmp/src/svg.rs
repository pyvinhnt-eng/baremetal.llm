//! Tiny hand-rolled SVG writer and the five benchmark charts.

use std::fmt::Write;

const COLORS: [&str; 6] = [
    "#2563eb", "#dc2626", "#059669", "#d97706", "#7c3aed", "#db2777",
];
const ANDROID_COLOR: &str = "#2563eb";
const BAREMETAL_COLOR: &str = "#dc2626";

fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c => out.push(c),
        }
    }
    out
}

#[derive(Debug)]
pub struct Svg {
    w: u32,
    h: u32,
    body: String,
}

impl Svg {
    pub fn new(w: u32, h: u32, title: &str, subtitle: &str) -> Self {
        let mut s = Self {
            w,
            h,
            body: String::new(),
        };
        let _ = write!(
            s.body,
            "<rect x=\"0\" y=\"0\" width=\"{w}\" height=\"{h}\" fill=\"#ffffff\"/>"
        );
        s.text(16.0, 24.0, 16, "start", "#111827", title);
        if !subtitle.is_empty() {
            s.text(16.0, 42.0, 11, "start", "#4b5563", subtitle);
        }
        s
    }
    pub fn text(&mut self, x: f64, y: f64, size: u32, anchor: &str, fill: &str, text: &str) {
        let _ = write!(
            self.body,
            "<text x=\"{x:.1}\" y=\"{y:.1}\" font-size=\"{size}\" font-family=\"monospace\" text-anchor=\"{anchor}\" fill=\"{fill}\">{}</text>",
            esc(text)
        );
    }
    pub fn rect(&mut self, x: f64, y: f64, w: f64, h: f64, fill: &str, stroke: &str) {
        let _ = write!(
            self.body,
            "<rect x=\"{x:.1}\" y=\"{y:.1}\" width=\"{:.1}\" height=\"{:.1}\" fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"0.5\"/>",
            w.max(0.0),
            h.max(0.0)
        );
    }
    pub fn line(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, stroke: &str, width: f64) {
        let _ = write!(
            self.body,
            "<line x1=\"{x1:.1}\" y1=\"{y1:.1}\" x2=\"{x2:.1}\" y2=\"{y2:.1}\" stroke=\"{stroke}\" stroke-width=\"{width:.1}\"/>"
        );
    }
    pub fn dashed_line(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, stroke: &str) {
        let _ = write!(
            self.body,
            "<line x1=\"{x1:.1}\" y1=\"{y1:.1}\" x2=\"{x2:.1}\" y2=\"{y2:.1}\" stroke=\"{stroke}\" stroke-width=\"0.7\" stroke-dasharray=\"2,3\"/>"
        );
    }
    pub fn polyline(&mut self, points: &[(f64, f64)], stroke: &str, width: f64) {
        if points.is_empty() {
            return;
        }
        let mut pts = String::new();
        for (i, (x, y)) in points.iter().enumerate() {
            if i > 0 {
                pts.push(' ');
            }
            let _ = write!(pts, "{x:.1},{y:.1}");
        }
        let _ = write!(
            self.body,
            "<polyline points=\"{pts}\" fill=\"none\" stroke=\"{stroke}\" stroke-width=\"{width:.1}\"/>"
        );
    }
    pub fn circle(&mut self, cx: f64, cy: f64, r: f64, fill: &str) {
        let _ = write!(
            self.body,
            "<circle cx=\"{cx:.1}\" cy=\"{cy:.1}\" r=\"{r:.1}\" fill=\"{fill}\"/>"
        );
    }
    pub fn finish(self) -> String {
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}\" height=\"{}\" viewBox=\"0 0 {} {}\">\n{}\n</svg>\n",
            self.w, self.h, self.w, self.h, self.body
        )
    }
}

#[derive(Clone, Debug)]
pub struct BarGroup {
    pub label: String,
    pub android: Option<f64>,
    pub baremetal: Option<f64>,
}

fn nice_max(v: f64) -> f64 {
    if !v.is_finite() || v <= 0.0 {
        1.0
    } else {
        v * 1.1
    }
}

/// Grouped bar chart: android-hosted vs physical-bare-metal per group.
/// `values` are raw; `scale` maps to display units (`unit`).
pub fn bar_chart_svg(
    title: &str,
    subtitle: &str,
    unit: &str,
    groups: &[BarGroup],
    scale: f64,
    decimals: usize,
) -> String {
    let left: f64 = 72.0;
    let top: f64 = 64.0;
    let plot_h: f64 = 200.0;
    let group_w: f64 = 96.0;
    let plot_w = (groups.len().max(1) as f64 * group_w).max(360.0);
    let width = (left + plot_w + 32.0).ceil() as u32;
    let height = (top + plot_h + 100.0).ceil() as u32;
    let mut svg = Svg::new(width, height, title, subtitle);
    // Legend.
    svg.rect(left, 52.0, 12.0, 12.0, ANDROID_COLOR, "none");
    svg.text(left + 16.0, 62.0, 10, "start", "#111827", "android-hosted");
    svg.rect(left + 132.0, 52.0, 12.0, 12.0, BAREMETAL_COLOR, "none");
    svg.text(
        left + 148.0,
        62.0,
        10,
        "start",
        "#111827",
        "physical-bare-metal",
    );

    let scaled = |v: Option<f64>| v.filter(|x| x.is_finite()).map(|x| x * scale);
    let max = groups
        .iter()
        .flat_map(|g| [scaled(g.android), scaled(g.baremetal)])
        .flatten()
        .fold(0.0f64, f64::max);
    let axis_max = nice_max(max);
    let baseline = top + plot_h;
    svg.line(left, top, left, baseline, "#374151", 1.0);
    svg.line(left, baseline, left + plot_w, baseline, "#374151", 1.0);

    if max <= 0.0 {
        svg.text(
            left + plot_w / 2.0,
            top + plot_h / 2.0,
            13,
            "middle",
            "#6b7280",
            "n/a (not measured) — no comparable data",
        );
        return svg.finish();
    }

    for tick in 0..=4 {
        let frac = tick as f64 / 4.0;
        let y = baseline - frac * plot_h;
        let val = axis_max * frac;
        svg.dashed_line(left, y, left + plot_w, y, "#e5e7eb");
        svg.text(
            left - 6.0,
            y + 3.0,
            9,
            "end",
            "#374151",
            &format!("{val:.decimals$}"),
        );
    }
    svg.text(14.0, top + plot_h / 2.0, 10, "middle", "#374151", unit);

    for (gi, g) in groups.iter().enumerate() {
        let gx = left + gi as f64 * group_w;
        let bar_w = 24.0;
        let bars = [
            (g.android, ANDROID_COLOR, gx + 18.0),
            (g.baremetal, BAREMETAL_COLOR, gx + 18.0 + bar_w + 6.0),
        ];
        for (val, color, x) in bars {
            match scaled(val) {
                Some(v) => {
                    let h = (v / axis_max * plot_h).clamp(0.0, plot_h);
                    let y = baseline - h;
                    svg.rect(x, y, bar_w, h, color, "none");
                    svg.text(
                        x + bar_w / 2.0,
                        y - 3.0,
                        9,
                        "middle",
                        "#111827",
                        &format!("{v:.decimals$}"),
                    );
                }
                None => {
                    svg.text(
                        x + bar_w / 2.0,
                        baseline - 4.0,
                        9,
                        "middle",
                        "#6b7280",
                        "n/a (not measured)",
                    );
                }
            }
        }
        svg.text(
            gx + group_w / 2.0,
            baseline + 18.0,
            9,
            "middle",
            "#111827",
            &g.label,
        );
    }
    svg.text(
        left + plot_w / 2.0,
        (height - 12) as f64,
        10,
        "middle",
        "#4b5563",
        "Only physical-device records are compared; host/QEMU values are never plotted as hardware.",
    );
    svg.finish()
}

#[derive(Clone, Debug)]
pub struct LineSeries {
    pub label: String,
    pub values_ms: Vec<f64>,
}

/// Per-token decode latency over time (decode step index) for each series.
pub fn line_chart_svg(title: &str, subtitle: &str, series: &[LineSeries]) -> String {
    let left: f64 = 72.0;
    let top: f64 = 64.0;
    let plot_w: f64 = 560.0;
    let plot_h: f64 = 220.0;
    let nonempty: Vec<&LineSeries> = series
        .iter()
        .filter(|s| s.values_ms.iter().any(|v| v.is_finite()))
        .collect();
    let legend_rows = nonempty.len().max(1).div_ceil(2);
    let height = (top + plot_h + 70.0 + legend_rows as f64 * 16.0).ceil() as u32;
    let width = (left + plot_w + 48.0).ceil() as u32;
    let mut svg = Svg::new(width, height, title, subtitle);
    let baseline = top + plot_h;
    svg.line(left, top, left, baseline, "#374151", 1.0);
    svg.line(left, baseline, left + plot_w, baseline, "#374151", 1.0);
    svg.text(
        14.0,
        top + plot_h / 2.0,
        10,
        "middle",
        "#374151",
        "ms/token",
    );
    svg.text(
        left + plot_w / 2.0,
        baseline + 32.0,
        10,
        "middle",
        "#374151",
        "decode step index",
    );

    if nonempty.is_empty() {
        svg.text(
            left + plot_w / 2.0,
            top + plot_h / 2.0,
            13,
            "middle",
            "#6b7280",
            "n/a (not measured) — no decode latency samples",
        );
        return svg.finish();
    }
    let max_len = nonempty
        .iter()
        .map(|s| s.values_ms.len())
        .max()
        .unwrap_or(0);
    let max_y = nonempty
        .iter()
        .flat_map(|s| s.values_ms.iter().copied())
        .filter(|v| v.is_finite())
        .fold(0.0f64, f64::max);
    let axis_max = nice_max(max_y);
    for tick in 0..=4 {
        let frac = tick as f64 / 4.0;
        let y = baseline - frac * plot_h;
        svg.dashed_line(left, y, left + plot_w, y, "#e5e7eb");
        svg.text(
            left - 6.0,
            y + 3.0,
            9,
            "end",
            "#374151",
            &format!("{:.3}", axis_max * frac),
        );
    }
    let x_at = |i: usize| -> f64 {
        if max_len <= 1 {
            left + plot_w / 2.0
        } else {
            left + plot_w * i as f64 / (max_len - 1) as f64
        }
    };
    svg.text(left, baseline + 16.0, 9, "middle", "#374151", "0");
    svg.text(
        left + plot_w,
        baseline + 16.0,
        9,
        "middle",
        "#374151",
        &format!("{}", max_len.saturating_sub(1)),
    );
    for (si, s) in nonempty.iter().enumerate() {
        let color = COLORS[si % COLORS.len()];
        let mut pts = Vec::new();
        for (i, &v) in s.values_ms.iter().enumerate() {
            if v.is_finite() {
                let y = baseline - (v / axis_max).clamp(0.0, 1.0) * plot_h;
                pts.push((x_at(i), y));
            }
        }
        svg.polyline(&pts, color, 1.8);
        for &(x, y) in &pts {
            svg.circle(x, y, 2.2, color);
        }
        let col = si % 2;
        let row = si / 2;
        let lx = left + col as f64 * 280.0;
        let ly = baseline + 52.0 + row as f64 * 16.0;
        svg.rect(lx, ly - 9.0, 10.0, 10.0, color, "none");
        svg.text(lx + 14.0, ly, 10, "start", "#111827", &s.label);
    }
    svg.text(
        left,
        (height - 8) as f64,
        9,
        "start",
        "#4b5563",
        "First measured run per record; higher values mean slower decode.",
    );
    svg.finish()
}
