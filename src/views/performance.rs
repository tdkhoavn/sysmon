//! The "Hiệu năng" page: every resource in a column on the left, the one
//! chosen in detail on the right.

use nsh_base::theme;
use nsh_core::prelude::*;
use sysmon_core::alerts::AlertMetric;
use sysmon_core::interfaces;
use sysmon_core::sample::*;
use sysmon_core::units;

use super::widgets::{SERIES_1, card, chart, heading, loading, no_alert, stat, unavailable};
use crate::monitor::Monitor;
use crate::strings;

/// One entry of the left column.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Resource {
    Cpu,
    Memory,
    Gpu(String),
    Drive(String),
    /// The Drives as one entry, when they are Unavailable.
    Drives,
    Volumes,
    Network(String),
    Battery,
    Fans,
}

fn resources(sample: &Sample, show_all_interfaces: bool) -> Vec<Resource> {
    let mut list = vec![Resource::Cpu, Resource::Memory];
    list.extend(sample.gpus.iter().map(|g| Resource::Gpu(g.id.clone())));
    match &sample.drives {
        Some(drives) => list.extend(drives.iter().map(|d| Resource::Drive(d.name.clone()))),
        None => list.push(Resource::Drives),
    }
    list.push(Resource::Volumes);
    list.extend(
        sample
            .interfaces
            .iter()
            .filter(|n| show_all_interfaces || interfaces::shown_by_default(n.kind))
            .map(|n| Resource::Network(n.name.clone())),
    );
    list.push(Resource::Battery);
    list.push(Resource::Fans);
    list
}

fn gpu<'a>(s: &'a Sample, id: &str) -> Option<&'a Gpu> {
    s.gpus.iter().find(|g| g.id == id)
}
fn drive<'a>(s: &'a Sample, name: &str) -> Option<&'a Drive> {
    s.drives.iter().flatten().find(|d| d.name == name)
}
fn interface<'a>(s: &'a Sample, name: &str) -> Option<&'a NetworkInterface> {
    s.interfaces.iter().find(|n| n.name == name)
}

/// The column's title for a resource.
fn title(r: &Resource, s: &Sample) -> String {
    match r {
        Resource::Cpu => strings::CPU.into(),
        Resource::Memory => strings::MEMORY.into(),
        Resource::Gpu(id) => gpu(s, id).map_or_else(|| strings::GPU.into(), |g| format!("{} {}", strings::GPU, g.name)),
        Resource::Drive(name) => {
            let kind = drive(s, name).map_or(DriveKind::Unknown, |d| d.kind);
            format!("{name} · {}", strings::drive_kind(kind))
        }
        Resource::Drives => strings::DRIVES.into(),
        Resource::Volumes => strings::VOLUMES.into(),
        Resource::Network(name) => name.clone(),
        Resource::Battery => strings::BATTERY.into(),
        Resource::Fans => strings::FANS.into(),
    }
}

/// The column's one-line value for a resource, and whether it is past an
/// Alert Rule's Threshold.
fn summary(r: &Resource, s: &Sample, m: &Monitor) -> (String, bool) {
    match r {
        Resource::Cpu => {
            let mut text = units::percent(s.cpu.usage_percent);
            if let Some(t) = s.cpu.temperature_c {
                text = format!("{text} · {}", units::celsius(t));
            }
            let hot = s.cpu.temperature_c.is_some_and(|t| m.breached(AlertMetric::CpuTemperature, t as f64));
            (text, hot || m.breached(AlertMetric::CpuUsage, s.cpu.usage_percent as f64))
        }
        Resource::Memory => {
            let p = s.memory.usage_percent();
            (format!("{} · {}", units::percent(p), units::bytes(s.memory.used_bytes)), m.breached(AlertMetric::MemoryUsage, p as f64))
        }
        Resource::Gpu(id) => match gpu(s, id) {
            Some(g) => {
                let usage = g.usage_percent.map(units::percent).unwrap_or_else(|| "–".into());
                let text = match g.temperature_c {
                    Some(t) => format!("{usage} · {}", units::celsius(t)),
                    None => usage,
                };
                (text, g.temperature_c.is_some_and(|t| m.breached(AlertMetric::GpuTemperature, t as f64)))
            }
            None => (strings::UNAVAILABLE.into(), false),
        },
        Resource::Drive(name) => match drive(s, name) {
            Some(d) => (format!("R {} · W {}", units::rate(d.read_bytes_per_sec), units::rate(d.write_bytes_per_sec)), false),
            None => (strings::UNAVAILABLE.into(), false),
        },
        Resource::Drives => (strings::UNAVAILABLE.into(), false),
        Resource::Volumes => {
            let fullest = s.volumes.iter().map(|v| v.usage_percent()).fold(0.0_f32, f32::max);
            let full = s.volumes.iter().any(|v| m.breached(AlertMetric::VolumeFull, v.usage_percent() as f64));
            (format!("{} · {}", s.volumes.len(), units::percent(fullest)), full)
        }
        Resource::Network(name) => match interface(s, name) {
            Some(n) => (format!("↓ {} · ↑ {}", units::rate(n.receive_bytes_per_sec), units::rate(n.transmit_bytes_per_sec)), false),
            None => (strings::UNAVAILABLE.into(), false),
        },
        Resource::Battery => match &s.battery {
            Some(b) => {
                let low = b.state == BatteryState::Discharging && m.breached(AlertMetric::BatteryLow, b.charge_percent as f64);
                (format!("{} · {}", units::percent(b.charge_percent), strings::battery_state(b.state)), low)
            }
            None => (strings::UNAVAILABLE.into(), false),
        },
        Resource::Fans => match s.fans.first() {
            Some(f) => (format!("{} RPM", f.rpm), false),
            None => (strings::UNAVAILABLE.into(), false),
        },
    }
}

/// The main series of a resource (0–100 for percentages), for the
/// sparkline and the big chart; empty when it has none.
fn series(r: &Resource, m: &Monitor) -> Vec<Vec<f64>> {
    let h = m.history;
    let one = |f: &dyn Fn(&Sample) -> Option<f64>| vec![h.with(|h| h.series(f).into_iter().map(|v| v.unwrap_or(0.0)).collect())];
    match r {
        Resource::Cpu => one(&|s| Some(s.cpu.usage_percent as f64)),
        Resource::Memory => one(&|s| Some(s.memory.usage_percent() as f64)),
        Resource::Gpu(id) => one(&|s| gpu(s, id).and_then(|g| g.usage_percent).map(f64::from)),
        Resource::Drive(name) => vec![
            one(&|s| drive(s, name).map(|d| d.read_bytes_per_sec)).remove(0),
            one(&|s| drive(s, name).map(|d| d.write_bytes_per_sec)).remove(0),
        ],
        Resource::Network(name) => vec![
            one(&|s| interface(s, name).map(|n| n.receive_bytes_per_sec)).remove(0),
            one(&|s| interface(s, name).map(|n| n.transmit_bytes_per_sec)).remove(0),
        ],
        Resource::Battery => one(&|s| s.battery.as_ref().map(|b| b.charge_percent as f64)),
        Resource::Drives | Resource::Volumes | Resource::Fans => Vec::new(),
    }
}

/// Whether the column draws a sparkline for a resource: not for the ones
/// without a series, nor while its metric is Unavailable.
fn has_chart(r: &Resource, s: &Sample) -> bool {
    match r {
        Resource::Drives | Resource::Volumes | Resource::Fans => false,
        Resource::Battery => s.battery.is_some(),
        _ => true,
    }
}

fn is_percent(r: &Resource) -> bool {
    matches!(r, Resource::Cpu | Resource::Memory | Resource::Gpu(_) | Resource::Battery)
}

pub fn performance_page() -> impl IntoElement {
    let m = Monitor::get();
    let selected = signal(Resource::Cpu);
    let list = move || {
        let all = m.settings.with(|s| s.show_all_interfaces);
        m.with_latest(|s| s.map(|s| resources(s, all)).unwrap_or_default())
    };
    view()
        .flex_row()
        .flex_1()
        .child(
            scroll()
                .w(px(280.0))
                .border_r_1()
                .border_color(move || theme().border)
                .bg(move || theme().sidebar)
                .child(view().p_2().gap_1().child(each(list, |r: &Resource| r.clone(), move |r, _| sidebar_item(r, selected)))),
        )
        .child(scroll().flex_1().child(view().p_6().gap_6().child(dynamic(move || detail(selected.get())))))
}

fn sidebar_item(r: ReadSignal<Resource>, selected: Signal<Resource>) -> impl IntoElement {
    let m = Monitor::get();
    let is_selected = move || r.with(|r| selected.with(|s| s == r));
    let summary = move || r.with(|r| m.with_latest(|s| s.map(|s| summary(r, s, &m)).unwrap_or_default()));
    let has_chart = move || r.with(|r| m.with_latest(|s| s.is_some_and(|s| has_chart(r, s))));
    view()
        .test_id(&format!("resource:{:?}", r.get_untracked()))
        .p_2()
        .gap_1()
        .rounded_md()
        .cursor_pointer()
        .bg(move || if is_selected() { theme().sidebar_accent } else { theme().sidebar })
        .hover(|s| s.bg(move || theme().sidebar_accent))
        .on_press(move || selected.set(r.get_untracked()))
        .child(text(move || r.with(|r| m.with_latest(|s| s.map(|s| title(r, s)).unwrap_or_default()))).text_sm().font_weight(FontWeight::MEDIUM).truncate())
        .child(
            text(move || summary().0)
                .text_xs()
                .tabular_nums()
                .text_color(move || if summary().1 { theme().destructive } else { theme().muted_foreground }),
        )
        .child(when(has_chart, move || {
            view()
                .test_id(&format!("sparkline:{:?}", r.get_untracked()))
                .child(chart(move || r.with(|r| series(r, &m)), if r.with(is_percent) { Some(100.0) } else { None }, 32.0, false))
        }))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DetailState {
    /// Before the first Sample.
    Loading,
    /// The resource is not in the latest Sample (a drive unplugged).
    Gone,
    Shown,
}

fn detail(r: Resource) -> AnyElement {
    let m = Monitor::get();
    let state = {
        let r = r.clone();
        computed(move || {
            m.with_latest(|s| match s {
                None => DetailState::Loading,
                Some(s) if !resources(s, true).contains(&r) => DetailState::Gone,
                Some(_) => DetailState::Shown,
            })
        })
    };
    dynamic(move || match state.get() {
        DetailState::Loading => loading().into_element(),
        DetailState::Gone => unavailable().into_element(),
        DetailState::Shown => untracked(|| match r.clone() {
            Resource::Cpu => cpu_detail().into_element(),
            Resource::Memory => memory_detail().into_element(),
            Resource::Gpu(id) => gpu_detail(id).into_element(),
            Resource::Drive(name) => drive_detail(name).into_element(),
            Resource::Drives => drives_unavailable_detail().into_element(),
            Resource::Volumes => volumes_detail().into_element(),
            Resource::Network(name) => network_detail(name).into_element(),
            Resource::Battery => battery_detail().into_element(),
            Resource::Fans => fans_detail().into_element(),
        }),
    })
    .into_element()
}

/// Reads a value of the latest Sample, or "–" before the first.
fn latest(m: Monitor, f: impl Fn(&Sample) -> String + 'static) -> impl Fn() -> String + 'static {
    move || m.with_latest(|s| s.map(&f).unwrap_or_else(|| "–".into()))
}

fn big_chart(r: Resource) -> impl IntoElement {
    let m = Monitor::get();
    let max = is_percent(&r).then_some(100.0);
    card()
        .child(text(strings::LAST_60S).text_xs().text_color(move || theme().muted_foreground))
        .child(chart(move || series(&r, &m), max, 200.0, true))
}

fn stats() -> View {
    view().flex_row().flex_wrap().gap_6()
}

fn cpu_detail() -> impl IntoElement {
    let m = Monitor::get();
    let cores = move || m.with_latest(|s| s.map_or(0, |s| s.cpu.core_usage_percent.len()));
    view()
        .gap_6()
        .child(heading(|| strings::CPU.into(), latest(m, |s| s.cpu.brand.clone())))
        .child(
            stats()
                .child(stat(strings::USAGE, latest(m, |s| units::percent(s.cpu.usage_percent)), move || {
                    m.with_latest(|s| s.is_some_and(|s| m.breached(AlertMetric::CpuUsage, s.cpu.usage_percent as f64)))
                }))
                .child(stat(strings::FREQUENCY, latest(m, |s| s.cpu.frequency_mhz.map(units::frequency).unwrap_or_else(|| strings::UNAVAILABLE.into())), no_alert))
                .child(stat(strings::TEMPERATURE, latest(m, |s| s.cpu.temperature_c.map(units::celsius).unwrap_or_else(|| strings::UNAVAILABLE.into())), move || {
                    m.with_latest(|s| s.and_then(|s| s.cpu.temperature_c).is_some_and(|t| m.breached(AlertMetric::CpuTemperature, t as f64)))
                }))
                .child(stat(strings::CORES, move || cores().to_string(), no_alert)),
        )
        .child(big_chart(Resource::Cpu))
        .child(
            view().grid().grid_cols(4).gap_3().child(each(
                move || (0..cores()).collect::<Vec<usize>>(),
                |i: &usize| *i,
                move |i, _| {
                    let i = i.get_untracked();
                    let usage = move || m.with_latest(|s| s.and_then(|s| s.cpu.core_usage_percent.get(i).copied()).unwrap_or(0.0));
                    card()
                        .p_2()
                        .gap_1()
                        .child(text(move || format!("{} · {}", strings::core(i), units::percent(usage()))).text_xs().tabular_nums())
                        .child(chart(
                            move || vec![m.history.with(|h| h.series(|s| s.cpu.core_usage_percent.get(i).map(|v| *v as f64)).into_iter().map(|v| v.unwrap_or(0.0)).collect())],
                            Some(100.0),
                            48.0,
                            false,
                        ))
                },
            )),
        )
}

fn memory_detail() -> impl IntoElement {
    let m = Monitor::get();
    view()
        .gap_6()
        .child(heading(|| strings::MEMORY.into(), latest(m, |s| format!("{} {}", strings::TOTAL, units::bytes(s.memory.total_bytes)))))
        .child(
            stats()
                .child(stat(strings::USED, latest(m, |s| format!("{} ({})", units::bytes(s.memory.used_bytes), units::percent(s.memory.usage_percent()))), move || {
                    m.with_latest(|s| s.is_some_and(|s| m.breached(AlertMetric::MemoryUsage, s.memory.usage_percent() as f64)))
                }))
                .child(stat(strings::FREE, latest(m, |s| units::bytes(s.memory.total_bytes.saturating_sub(s.memory.used_bytes))), no_alert))
                .child(stat(strings::SWAP, latest(m, |s| {
                    if s.memory.swap_total_bytes == 0 {
                        strings::UNAVAILABLE.into()
                    } else {
                        format!("{} / {}", units::bytes(s.memory.swap_used_bytes), units::bytes(s.memory.swap_total_bytes))
                    }
                }), no_alert)),
        )
        .child(big_chart(Resource::Memory))
}

fn gpu_detail(id: String) -> impl IntoElement {
    let m = Monitor::get();
    let field = {
        let id = id.clone();
        move |f: fn(&Gpu) -> String| {
            let id = id.clone();
            latest(m, move |s| gpu(s, &id).map(f).unwrap_or_else(|| strings::UNAVAILABLE.into()))
        }
    };
    let hot = {
        let id = id.clone();
        move || m.with_latest(|s| s.and_then(|s| gpu(s, &id)).and_then(|g| g.temperature_c).is_some_and(|t| m.breached(AlertMetric::GpuTemperature, t as f64)))
    };
    fn or_unavailable(v: Option<String>) -> String {
        v.unwrap_or_else(|| strings::UNAVAILABLE.into())
    }
    view()
        .gap_6()
        .child(heading(|| strings::GPU.into(), field(|g| g.name.clone())))
        .child(
            stats()
                .child(stat(strings::USAGE, field(|g| or_unavailable(g.usage_percent.map(units::percent))), no_alert))
                .child(stat(strings::VRAM, field(|g| or_unavailable(match (g.memory_used_bytes, g.memory_total_bytes) {
                    (Some(u), Some(t)) => Some(format!("{} / {}", units::bytes(u), units::bytes(t))),
                    _ => None,
                })), no_alert))
                .child(stat(strings::TEMPERATURE, field(|g| or_unavailable(g.temperature_c.map(units::celsius))), hot)),
        )
        .child(big_chart(Resource::Gpu(id)))
}

fn drive_detail(name: String) -> impl IntoElement {
    let m = Monitor::get();
    let field = {
        let name = name.clone();
        move |f: fn(&Drive) -> String| {
            let name = name.clone();
            latest(m, move |s| drive(s, &name).map(f).unwrap_or_else(|| strings::UNAVAILABLE.into()))
        }
    };
    view()
        .gap_6()
        .child(heading({ let n = name.clone(); move || n.clone() }, field(|d| d.model.clone().unwrap_or_default())))
        .child(
            stats()
                .child(stat(strings::KIND, field(|d| strings::drive_kind(d.kind).into()), no_alert))
                .child(stat(strings::CAPACITY, field(|d| d.capacity_bytes.map(units::bytes).unwrap_or_else(|| strings::UNAVAILABLE.into())), no_alert))
                .child(stat(strings::READ, field(|d| units::rate(d.read_bytes_per_sec)), no_alert))
                .child(stat(strings::WRITE, field(|d| units::rate(d.write_bytes_per_sec)), no_alert)),
        )
        .child(big_chart(Resource::Drive(name)))
}

fn drives_unavailable_detail() -> impl IntoElement {
    view().gap_6().child(heading(|| strings::DRIVES.into(), || String::new())).child(unavailable())
}

fn volumes_detail() -> impl IntoElement {
    let m = Monitor::get();
    let volumes = move || m.with_latest(|s| s.map(|s| s.volumes.clone()).unwrap_or_default());
    view()
        .gap_6()
        .child(heading(|| strings::VOLUMES.into(), latest(m, |s| format!("{} phân vùng", s.volumes.len()))))
        .child(view().gap_3().child(each(volumes, |v: &Volume| v.mount_point.clone(), move |v, _| {
            let full = move || v.with(|v| m.breached(AlertMetric::VolumeFull, v.usage_percent() as f64));
            card()
                .test_id(&format!("volume:{}", v.with_untracked(|v| v.mount_point.clone())))
                .child(
                    view()
                        .flex_row()
                        .justify_between()
                        .child(text(move || v.with(|v| format!("{} · {}", v.mount_point, v.file_system))).font_weight(FontWeight::MEDIUM))
                        .child(
                            text(move || v.with(|v| format!("{} / {} ({})", units::bytes(v.used_bytes()), units::bytes(v.total_bytes), units::percent(v.usage_percent()))))
                                .tabular_nums()
                                .text_color(move || if full() { theme().destructive } else { theme().foreground }),
                        ),
                )
                .child(
                    view().h(px(8.0)).rounded_full().overflow_hidden().bg(move || theme().muted).child(
                        view()
                            .h_full()
                            .rounded_full()
                            .w(move || nsh_core::geometry::relative(v.with(|v| v.usage_percent() / 100.0)))
                            .bg(move || if full() { theme().destructive } else { SERIES_1 }),
                    ),
                )
        })))
}

fn network_detail(name: String) -> impl IntoElement {
    let m = Monitor::get();
    let field = {
        let name = name.clone();
        move |f: fn(&NetworkInterface) -> String| {
            let name = name.clone();
            latest(m, move |s| interface(s, &name).map(f).unwrap_or_else(|| strings::UNAVAILABLE.into()))
        }
    };
    view()
        .gap_6()
        .child(heading({ let n = name.clone(); move || n.clone() }, field(|n| strings::interface_kind(n.kind).into())))
        .child(
            stats()
                .child(stat(strings::DOWNLOAD, field(|n| units::rate(n.receive_bytes_per_sec)), no_alert))
                .child(stat(strings::UPLOAD, field(|n| units::rate(n.transmit_bytes_per_sec)), no_alert)),
        )
        .child(big_chart(Resource::Network(name)))
}

fn battery_detail() -> impl IntoElement {
    let m = Monitor::get();
    let has_battery = move || m.with_latest(|s| s.is_some_and(|s| s.battery.is_some()));
    let field = move |f: fn(&Battery) -> String| latest(m, move |s| s.battery.as_ref().map(f).unwrap_or_else(|| strings::UNAVAILABLE.into()));
    let low = move || {
        m.with_latest(|s| {
            s.and_then(|s| s.battery.as_ref())
                .is_some_and(|b| b.state == BatteryState::Discharging && m.breached(AlertMetric::BatteryLow, b.charge_percent as f64))
        })
    };
    view()
        .gap_6()
        .child(heading(|| strings::BATTERY.into(), field(|b| strings::battery_state(b.state).into())))
        .child(when(has_battery, move || {
            view()
                .gap_6()
                .child(
                    stats()
                        .child(stat(strings::CHARGE, field(|b| units::percent(b.charge_percent)), low))
                        .child(stat(strings::STATE, field(|b| strings::battery_state(b.state).into()), no_alert))
                        .child(stat(strings::TIME_LEFT, field(|b| b.time_remaining_secs.map(units::duration).unwrap_or_else(|| "–".into())), no_alert))
                        .child(stat(strings::WEAR, field(|b| b.wear_percent.map(units::percent).unwrap_or_else(|| strings::UNAVAILABLE.into())), no_alert)),
                )
                .child(big_chart(Resource::Battery))
        }).otherwise(unavailable))
}

fn fans_detail() -> impl IntoElement {
    let m = Monitor::get();
    let fans = move || m.with_latest(|s| s.map(|s| s.fans.clone()).unwrap_or_default());
    let has_fans = move || m.with_latest(|s| s.is_some_and(|s| !s.fans.is_empty()));
    view()
        .gap_6()
        .child(heading(|| strings::FANS.into(), latest(m, |s| format!("{} quạt", s.fans.len()))))
        .child(when(has_fans, move || {
            card().child(each(fans, |f: &Fan| f.label.clone(), |f, _| {
                view()
                    .flex_row()
                    .justify_between()
                    .py_1()
                    .child(text(move || f.with(|f| f.label.clone())))
                    .child(text(move || f.with(|f| format!("{} RPM", f.rpm))).tabular_nums())
            }))
        }).otherwise(unavailable))
}
