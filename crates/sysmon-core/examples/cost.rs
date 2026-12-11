//! Times each part of a Sample: `cargo run --release -p sysmon-core --example cost`.
use std::time::{Duration, Instant};
use sysinfo::*;

fn time(name: &str, n: u32, mut f: impl FnMut()) {
    let t = Instant::now();
    for _ in 0..n { f(); std::thread::sleep(Duration::from_millis(5)); }
    let per = (t.elapsed() - Duration::from_millis(5) * n) / n;
    println!("{name:12} {:>8.2} ms", per.as_secs_f64() * 1000.0);
}

fn main() {
    let mut sys = System::new().unwrap();
    let pk = ProcessRefreshKind::nothing().without_tasks().with_cpu().with_memory().with_disk_usage().with_user(UpdateKind::OnlyIfNotSet);
    let mut disks = Disks::new_with_refreshed_list().unwrap();
    let mut nets = Networks::new_with_refreshed_list().unwrap();
    let mut comps = Components::new_with_refreshed_list().unwrap();
    let mut gpus = Gpus::new_with_refreshed_list().unwrap();
    let mgr = starship_battery::Manager::new().unwrap();
    time("cpu", 20, || sys.refresh_cpu_specifics(CpuRefreshKind::everything()));
    time("memory", 20, || sys.refresh_memory());
    time("processes", 20, || { sys.refresh_processes_specifics(ProcessesToUpdate::All, true, pk); });
    time("disks", 20, || disks.refresh(true));
    time("networks", 20, || nets.refresh(true));
    time("components", 20, || comps.refresh(false));
    time("gpus", 20, || gpus.refresh(true));
    time("battery", 20, || { let _ = mgr.batteries().map(|b| b.count()); });
    let mut src = sysmon_core::source::SystemSource::new().unwrap();
    use sysmon_core::source::SampleSource;
    time("whole sample", 20, || { src.sample(); });
}
