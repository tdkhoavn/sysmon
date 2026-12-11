//! Small pieces the pages share: charts, labeled values, headings.

use nsh_base::plot::{Curve, Scale, area, grid, line, plot};
use nsh_base::theme;
use nsh_core::element::{RowAccessor, Rows};
use nsh_core::prelude::*;

use crate::strings;

/// The first series of a chart (usage, download, read): blue.
pub const SERIES_1: AdaptiveColor = AdaptiveColor::rgb(0x2563eb, 0x3b82f6);
/// The second (upload, write): orange.
pub const SERIES_2: AdaptiveColor = AdaptiveColor::rgb(0xea580c, 0xfb923c);
/// A switch that is on.
pub const ON: AdaptiveColor = AdaptiveColor::rgb(0x16a34a, 0x22c55e);

/// A line chart of one or two series, oldest first. `max`: a fixed top
/// (100 for percentages); `None` scales to the data.
pub fn chart(
    series: impl Fn() -> Vec<Vec<f64>> + 'static,
    max: Option<f64>,
    height: f32,
    interactive: bool,
) -> impl IntoElement {
    let series = computed(series);
    let rows = move || {
        series.with(|series| {
            let len = series.iter().map(Vec::len).max().unwrap_or(0).max(2);
            let columns = series.iter().enumerate().map(|(i, s)| (SharedString::from(format!("s{i}")), s.clone()));
            Rows::from_columns(len, columns)
        })
    };
    let top = move || {
        max.unwrap_or_else(|| series.with(|s| s.iter().flatten().copied().fold(0.0_f64, f64::max)).max(1.0) * 1.1)
    };
    let lines = move || series.with(Vec::len);
    let mut p = plot()
        .interactive(interactive)
        .h(px(height))
        .w_full()
        .y_scale(move || Some(Scale::Linear { domain: Some([0.0, top()]), reverse: false }))
        .data(rows)
        .y(RowAccessor::key("s0"));
    if interactive {
        p = p.child(grid().stroke_color(move || theme().border));
    }
    p.child(area().y1(RowAccessor::key("s0")).curve(Curve::Linear).fill_color(SERIES_1).opacity(0.2))
        .child(line().y(RowAccessor::key("s0")).curve(Curve::Linear).stroke_color(SERIES_1))
        .child(when(move || lines() > 1, move || {
            line().y(RowAccessor::key("s1")).curve(Curve::Linear).stroke_color(SERIES_2)
        }))
}

/// A small label above its value; the value turns the alert color when
/// `alert` says so.
pub fn stat(
    label: impl Into<SharedString>,
    value: impl Fn() -> String + 'static,
    alert: impl Fn() -> bool + 'static,
) -> impl IntoElement {
    let alert = std::rc::Rc::new(alert);
    view()
        .gap_1()
        .min_w(px(140.0))
        .child(text(label.into()).text_xs().text_color(move || theme().muted_foreground))
        .child(
            text(value)
                .text_lg()
                .font_weight(FontWeight::SEMIBOLD)
                .tabular_nums()
                .text_color(move || if alert() { theme().destructive } else { theme().foreground }),
        )
}

pub fn no_alert() -> bool {
    false
}

/// A page's title and, under it, a muted subtitle.
pub fn heading(title: impl Fn() -> String + 'static, subtitle: impl Fn() -> String + 'static) -> impl IntoElement {
    view()
        .gap_1()
        .child(text(title).text_2xl().font_weight(FontWeight::SEMIBOLD))
        .child(text(subtitle).text_sm().text_color(move || theme().muted_foreground))
}

/// "Đang đọc số liệu…", before the first Sample.
pub fn loading() -> impl IntoElement {
    view()
        .p_6()
        .items_center()
        .child(text(strings::LOADING).text_color(move || theme().muted_foreground))
}

/// "Không có dữ liệu", for metrics the machine does not report.
pub fn unavailable() -> impl IntoElement {
    view()
        .p_6()
        .items_center()
        .child(text(strings::UNAVAILABLE).text_color(move || theme().muted_foreground))
}

/// A card: the theme's card color, rounded, padded.
pub fn card() -> View {
    view().p_4().gap_3().rounded_lg().border_1().border_color(move || theme().border).bg(move || theme().card)
}
