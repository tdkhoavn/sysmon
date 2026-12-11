//! The "Cài đặt" page: Sampling Interval, interfaces, launch at login and
//! the Alert Rules. Every change is saved at once.

use nsh_base::{SelectItem, number_input, select, switch, theme};
use nsh_core::prelude::*;
use sysmon_core::alerts::AlertMetric;
use sysmon_core::autostart;
use sysmon_core::settings::SAMPLING_INTERVALS_MS;

use super::widgets::{ON, card};
use crate::monitor::Monitor;
use crate::strings;

fn row(label: impl Into<SharedString>) -> View {
    view().flex_row().items_center().justify_between().gap_4().min_h(px(36.0)).child(text(label.into()))
}

fn toggle(on: impl Fn() -> bool + 'static, set: impl Fn(bool) + 'static) -> impl IntoElement {
    let on = std::rc::Rc::new(on);
    let (a, b) = (on.clone(), on.clone());
    switch()
        .checked(move || on())
        .on_change(move |v: &bool| set(*v))
        .track_style(move |s| s.w(px(40.0)).h(px(22.0)).rounded_full().p(px(2.0)).bg(move || if a() { ON } else { theme().muted }))
        .thumb_style(move |s| s.size(px(18.0)).rounded_full().bg(rgb(0xffffff)).ml(px(if b() { 18.0 } else { 0.0 })))
}

fn number(value: impl Fn() -> f64 + 'static, set: impl Fn(f64) + 'static, label: String) -> impl IntoElement {
    number_input()
        .accessibility_label(label)
        .value(move || Some(value()))
        .min(0.0)
        .on_change(move |v: &Option<f64>| {
            if let Some(v) = v {
                set(*v)
            }
        })
        .input_style(move |s| s.w(px(80.0)).h(px(30.0)).px_2().rounded_md().border_1().border_color(move || theme().input))
}

pub fn settings_page() -> impl IntoElement {
    let m = Monitor::get();
    let error = signal(String::new());
    let interval_items: Vec<SelectItem> =
        SAMPLING_INTERVALS_MS.iter().map(|&ms| SelectItem::new(ms.to_string(), strings::interval(ms))).collect();

    let general = card()
        .child(text(strings::SETTINGS).text_lg().font_weight(FontWeight::SEMIBOLD))
        .child(
            row(strings::SAMPLING_INTERVAL).child(
                select()
                    .accessibility_label(strings::SAMPLING_INTERVAL)
                    .items(interval_items)
                    .value(move || Some(SharedString::from(m.settings.with(|s| s.sampling_interval_ms.to_string()))))
                    .trigger(
                        view()
                            .w(px(140.0))
                            .h(px(32.0))
                            .px_3()
                            .justify_center()
                            .rounded_md()
                            .border_1()
                            .border_color(move || theme().input)
                            .child(text(move || strings::interval(m.settings.with(|s| s.sampling_interval_ms)))),
                    )
                    .on_change(move |v: &Option<SharedString>| {
                        if let Some(ms) = v.as_ref().and_then(|v| v.parse::<u64>().ok()) {
                            m.update_settings(|s| s.sampling_interval_ms = ms);
                        }
                    }),
            ),
        )
        .child(row(strings::SHOW_ALL_INTERFACES).child(toggle(
            move || m.settings.with(|s| s.show_all_interfaces),
            move |v| m.update_settings(|s| s.show_all_interfaces = v),
        )))
        .child(row(strings::LAUNCH_AT_LOGIN).child(toggle(
            move || m.settings.with(|s| s.launch_at_login),
            move |v| {
                let done = std::env::current_exe().and_then(|exe| autostart::set_enabled(v, &exe));
                match done {
                    Ok(()) => {
                        error.set(String::new());
                        m.update_settings(|s| s.launch_at_login = v);
                    }
                    Err(e) => {
                        log::error!("launch at login: {e}");
                        error.set(strings::LAUNCH_AT_LOGIN_FAILED.into());
                    }
                }
            },
        )))
        .child(text(move || error.get()).text_sm().text_color(move || theme().destructive));

    let alerts = card()
        .child(text(strings::ALERTS).text_lg().font_weight(FontWeight::SEMIBOLD))
        .child(text(strings::COOLDOWN_NOTE).text_sm().text_color(move || theme().muted_foreground))
        .child(
            view()
                .flex_row()
                .gap_4()
                .child(view().flex_1())
                .child(text(strings::THRESHOLD).text_xs().w(px(80.0)).text_color(move || theme().muted_foreground))
                .child(text(strings::SUSTAIN).text_xs().w(px(80.0)).text_color(move || theme().muted_foreground)),
        )
        .children(AlertMetric::ALL.into_iter().map(move |metric| {
            let rule = move || m.settings.with(|s| s.rule(metric).cloned().expect("every rule exists"));
            view()
                .test_id(&format!("rule:{metric:?}"))
                .flex_row()
                .items_center()
                .gap_4()
                .child(toggle(move || rule().enabled, move |v| m.update_settings(|s| s.rule_mut(metric).unwrap().enabled = v)))
                .child(text(strings::metric(metric)).flex_1())
                .child(number(
                    move || rule().threshold,
                    move |v| m.update_settings(|s| s.rule_mut(metric).unwrap().threshold = v),
                    format!("{} {}", strings::THRESHOLD, strings::metric(metric)),
                ))
                .child(number(
                    move || rule().sustain_secs as f64,
                    move |v| m.update_settings(|s| s.rule_mut(metric).unwrap().sustain_secs = v.round() as u64),
                    format!("{} {}", strings::SUSTAIN, strings::metric(metric)),
                ))
        }));

    scroll().flex_1().child(view().p_6().gap_6().max_w(px(720.0)).child(general).child(alerts))
}
