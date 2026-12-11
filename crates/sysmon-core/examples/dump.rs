//! Prints two Samples of this machine: `cargo run -p sysmon-core --example dump`.
use sysmon_core::source::{SampleSource, SystemSource};
use sysmon_core::units;

fn main() {
    let mut src = SystemSource::new().expect("sysinfo");
    std::thread::sleep(std::time::Duration::from_secs(1));
    let mut s = src.sample();
    s.processes.sort_by(|a, b| b.cpu_percent.total_cmp(&a.cpu_percent));
    println!("CPU {} {} cores={} freq={:?} temp={:?}", s.cpu.brand, units::percent(s.cpu.usage_percent), s.cpu.core_usage_percent.len(), s.cpu.frequency_mhz.map(units::frequency), s.cpu.temperature_c);
    println!("RAM {} / {}  swap {} / {}", units::bytes(s.memory.used_bytes), units::bytes(s.memory.total_bytes), units::bytes(s.memory.swap_used_bytes), units::bytes(s.memory.swap_total_bytes));
    for g in &s.gpus { println!("GPU {g:?}"); }
    if s.drives.is_none() { println!("Drives Unavailable"); }
    for d in s.drives.iter().flatten() { println!("Drive {} {:?} {:?} {:?} r={} w={}", d.name, d.kind, d.model, d.capacity_bytes.map(units::bytes), units::rate(d.read_bytes_per_sec), units::rate(d.write_bytes_per_sec)); }
    for v in &s.volumes { println!("Volume {} {} {} / {}", v.mount_point, v.file_system, units::bytes(v.used_bytes()), units::bytes(v.total_bytes)); }
    for n in &s.interfaces { println!("Net {} {:?} ↓{} ↑{}", n.name, n.kind, units::rate(n.receive_bytes_per_sec), units::rate(n.transmit_bytes_per_sec)); }
    println!("Battery {:?}", s.battery);
    println!("Fans {:?}", s.fans);
    for p in s.processes.iter().take(5) { println!("Proc {} {} {:?} {:.1}% {} mine={}", p.pid, p.name, p.user, p.cpu_percent, units::bytes(p.memory_bytes), p.owned_by_current_user); }
    println!("{} processes", s.processes.len());
}
