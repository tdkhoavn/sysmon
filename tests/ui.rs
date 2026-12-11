//! The app driven headless on the demo machine (`DemoApp`: a fake Sample
//! Source, no settings file).

use std::sync::Arc;
use std::time::Duration;

use nsh_app_sysmon::{AppConfig, monitor_app};
use nsh_core::element::Root;
use nsh_core::prelude::*;
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use sysmon_core::source::{FakeSource, demo_sample};

/// The demo machine on an OS where the physical Drives cannot be read.
#[component]
fn DemoAppWithoutDrives() -> impl IntoElement {
    let source = || {
        let sample = sysmon_core::sample::Sample { drives: None, ..demo_sample() };
        Box::new(FakeSource::new([sample])) as Box<dyn sysmon_core::source::SampleSource>
    };
    monitor_app(AppConfig { source: Arc::new(source), ..AppConfig::demo() })
}

/// The demo machine as a desktop: no battery.
#[component]
fn DemoAppWithoutBattery() -> impl IntoElement {
    let source = || {
        let sample = sysmon_core::sample::Sample { battery: None, ..demo_sample() };
        Box::new(FakeSource::new([sample])) as Box<dyn sysmon_core::source::SampleSource>
    };
    monitor_app(AppConfig { source: Arc::new(source), ..AppConfig::demo() })
}

fn start() -> Headless {
    start_root(Root::of::<nsh_app_sysmon::DemoApp>())
}

fn start_root(root: Root) -> Headless {
    let mut config = EngineConfig::new(root);
    // A desktop: the app's own window, which the tests close.
    config.environment.os = nsh_core::platform::Os::Linux;
    let mut app = Headless::start(config).expect("engine");
    // The first Sample arrives after one Sampling Interval (1 s).
    app.wait_for_within("Demo CPU 8-Core", Duration::from_secs(5)).expect("first sample");
    app
}

#[test]
fn performance_lists_every_resource() {
    let app = start();
    for shown in ["CPU", "RAM", "GPU Demo GPU", "nvme0n1 · SSD", "sda · HDD", "Phân vùng", "wlan0", "Pin", "Quạt"] {
        assert!(app.shows(shown), "{shown} is not shown");
    }
    // Virtual interfaces are hidden by default.
    assert!(!app.shows("docker0"));
    assert!(app.shows("37% · 68 °C"));
    assert!(app.shows("4.20 GHz"));
}

#[test]
fn choosing_a_resource_shows_its_detail() {
    let mut app = start();
    app.press("id:resource:Drive(\"sda\")").unwrap();
    app.wait_for("Demo HDD").unwrap();
    app.press("id:resource:Battery").unwrap();
    app.wait_for("3 giờ 20 phút").unwrap();
    app.press("id:resource:Volumes").unwrap();
    app.wait_for("id:volume:/home").unwrap();
}

#[test]
fn unavailable_drives_show_as_one_entry() {
    let mut app = start_root(Root::of::<DemoAppWithoutDrives>());
    assert!(!app.shows("nvme0n1 · SSD"));
    // In the column: its title and, as its value, Unavailable.
    assert!(app.shows("Ổ đĩa"));
    assert!(app.shows("Không có dữ liệu"));
    // Its detail replaces the CPU's.
    app.press("id:resource:Drives").unwrap();
    app.wait_for_gone("Số luồng", Duration::from_secs(2)).unwrap();
}

#[test]
fn unavailable_battery_draws_no_sparkline() {
    let mut app = start();
    app.wait_for("id:sparkline:Battery").expect("the demo battery has a sparkline");
    let mut app = start_root(Root::of::<DemoAppWithoutBattery>());
    app.wait_for("id:resource:Battery").unwrap();
    app.wait_for("id:sparkline:Cpu").unwrap();
    app.wait_for_gone("id:sparkline:Battery", Duration::ZERO).expect("no sparkline while the battery is Unavailable");
}

#[test]
fn processes_are_searchable() {
    let mut app = start();
    app.press("Tiến trình").unwrap();
    app.wait_for("firefox").unwrap();
    assert!(app.shows("systemd"));
    app.type_text("process-search", "fire").unwrap();
    app.wait_for_gone("systemd", Duration::from_secs(2)).unwrap();
    assert!(app.shows("firefox"));
}

#[test]
fn settings_show_every_alert_rule() {
    let mut app = start();
    app.press("settings").unwrap();
    app.wait_for("Cảnh báo").unwrap();
    for rule in ["CPU quá tải (%)", "RAM sắp đầy (%)", "Phân vùng sắp đầy (%)", "CPU quá nóng (°C)", "GPU quá nóng (°C)", "Pin yếu (%)"] {
        assert!(app.shows(rule), "{rule} is not shown");
    }
}

#[test]
fn closing_the_window_keeps_the_app_in_the_tray() {
    let mut app = start();
    app.press_window_close("main").unwrap();
    assert!(!app.quit(), "the app must keep running in the tray");
    assert_eq!(app.window_state("main").unwrap(), None, "the window is closed");
}
