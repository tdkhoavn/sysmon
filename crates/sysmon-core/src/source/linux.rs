//! What `sysinfo` does not read on Linux: Drives (from `/proc/diskstats`
//! and `/sys/block`), Fans and GPU temperatures (from `/sys/class/hwmon`).

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use crate::sample::{DriveKind, Fan};

const SECTOR_BYTES: u64 = 512;

/// Cumulative bytes read and written by a device since boot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IoTotals {
    pub read_bytes: u64,
    pub written_bytes: u64,
}

/// Parses `/proc/diskstats`: device name → totals.
pub fn parse_diskstats(text: &str) -> HashMap<String, IoTotals> {
    text.lines()
        .filter_map(|line| {
            let f: Vec<&str> = line.split_whitespace().collect();
            // major minor name reads merged sectors_read ms writes merged sectors_written ...
            if f.len() < 10 {
                return None;
            }
            let read = f[5].parse::<u64>().ok()?;
            let written = f[9].parse::<u64>().ok()?;
            Some((f[2].to_owned(), IoTotals { read_bytes: read * SECTOR_BYTES, written_bytes: written * SECTOR_BYTES }))
        })
        .collect()
}

pub fn read_diskstats() -> HashMap<String, IoTotals> {
    fs::read_to_string("/proc/diskstats").map(|t| parse_diskstats(&t)).unwrap_or_default()
}

/// A physical block device as `/sys/block` describes it.
#[derive(Debug, Clone, PartialEq)]
pub struct BlockDevice {
    pub name: String,
    pub model: Option<String>,
    pub kind: DriveKind,
    pub capacity_bytes: Option<u64>,
}

/// Names that are never physical Drives even when they have a device link.
fn is_pseudo(name: &str) -> bool {
    ["loop", "ram", "zram", "dm-", "md", "sr", "fd", "nbd"].iter().any(|p| name.starts_with(p))
}

/// The physical Drives under `sys_block` (normally `/sys/block`).
pub fn block_devices(sys_block: &Path) -> Vec<BlockDevice> {
    let Ok(entries) = fs::read_dir(sys_block) else { return Vec::new() };
    let mut devices: Vec<BlockDevice> = entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let dir = entry.path();
            if is_pseudo(&name) || !dir.join("device").exists() {
                return None;
            }
            let read = |rel: &str| fs::read_to_string(dir.join(rel)).ok().map(|s| s.trim().to_owned());
            let kind = match read("queue/rotational").as_deref() {
                Some("0") => DriveKind::Ssd,
                Some("1") => DriveKind::Hdd,
                _ => DriveKind::Unknown,
            };
            let capacity_bytes = read("size").and_then(|s| s.parse::<u64>().ok()).map(|n| n * SECTOR_BYTES);
            let model = read("device/model").filter(|m| !m.is_empty());
            Some(BlockDevice { name, model, kind, capacity_bytes })
        })
        .collect();
    devices.sort_by(|a, b| a.name.cmp(&b.name));
    devices
}

/// Fans under `hwmon_root` (normally `/sys/class/hwmon`) that report a speed.
pub fn fans(hwmon_root: &Path) -> Vec<Fan> {
    let Ok(entries) = fs::read_dir(hwmon_root) else { return Vec::new() };
    let mut hwmons: Vec<_> = entries.flatten().map(|e| e.path()).collect();
    hwmons.sort();
    let mut fans = Vec::new();
    for dir in hwmons {
        let chip = fs::read_to_string(dir.join("name")).map(|s| s.trim().to_owned()).unwrap_or_default();
        for i in 1..=16 {
            let Ok(rpm) = fs::read_to_string(dir.join(format!("fan{i}_input"))) else { continue };
            let Ok(rpm) = rpm.trim().parse::<u32>() else { continue };
            let label = fs::read_to_string(dir.join(format!("fan{i}_label")))
                .map(|s| s.trim().to_owned())
                .unwrap_or_else(|_| format!("{chip} fan{i}"));
            fans.push(Fan { label, rpm });
        }
    }
    fans
}

/// GPU temperatures under `hwmon_root` keyed by PCI address
/// (`0000:03:00.0`), for drivers that expose hwmon (amdgpu, i915, xe,
/// nouveau).
pub fn gpu_temperatures(hwmon_root: &Path) -> HashMap<String, f32> {
    let Ok(entries) = fs::read_dir(hwmon_root) else { return HashMap::new() };
    let mut temps = HashMap::new();
    for dir in entries.flatten().map(|e| e.path()) {
        let chip = fs::read_to_string(dir.join("name")).map(|s| s.trim().to_owned()).unwrap_or_default();
        if !["amdgpu", "i915", "xe", "nouveau", "radeon"].contains(&chip.as_str()) {
            continue;
        }
        let Some(pci) = fs::read_link(dir.join("device")).ok().and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned())) else {
            continue;
        };
        if let Some(t) = fs::read_to_string(dir.join("temp1_input")).ok().and_then(|s| s.trim().parse::<f32>().ok()) {
            temps.insert(pci, t / 1000.0);
        }
    }
    temps
}

/// Whether `/sys/class/net/<name>/device` exists: backed by hardware.
pub fn interface_has_device(name: &str) -> bool {
    Path::new("/sys/class/net").join(name).join("device").exists()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_diskstats() {
        let text = "\
 259       0 nvme0n1 1000 0 2000 0 500 0 4000 0 0 0 0 0 0 0 0 0 0
   7       0 loop0 1 0 2 0 0 0 0 0 0 0 0
 short line";
        let stats = parse_diskstats(text);
        assert_eq!(stats["nvme0n1"], IoTotals { read_bytes: 2000 * 512, written_bytes: 4000 * 512 });
        assert_eq!(stats["loop0"], IoTotals { read_bytes: 2 * 512, written_bytes: 0 });
        assert_eq!(stats.len(), 2);
    }

    fn fake_sys(root: &Path) {
        let mk = |rel: &str, content: &str| {
            let p = root.join(rel);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, content).unwrap();
        };
        mk("block/nvme0n1/device/model", "Fast SSD  \n");
        mk("block/nvme0n1/queue/rotational", "0\n");
        mk("block/nvme0n1/size", "1000\n");
        mk("block/sda/device/model", "Big HDD\n");
        mk("block/sda/queue/rotational", "1\n");
        mk("block/loop0/device/x", "");
        mk("block/dm-0/queue/rotational", "0\n");
        mk("hwmon/hwmon0/name", "thinkpad\n");
        mk("hwmon/hwmon0/fan1_input", "2100\n");
        mk("hwmon/hwmon0/fan2_input", "0\n");
        mk("hwmon/hwmon0/fan2_label", "Aux\n");
        mk("hwmon/hwmon1/name", "k10temp\n");
    }

    #[test]
    fn reads_block_devices_and_fans() {
        let root = std::env::temp_dir().join(format!("sysmon-sys-{}", std::process::id()));
        fake_sys(&root);
        let devices = block_devices(&root.join("block"));
        assert_eq!(
            devices,
            vec![
                BlockDevice { name: "nvme0n1".into(), model: Some("Fast SSD".into()), kind: DriveKind::Ssd, capacity_bytes: Some(512_000) },
                BlockDevice { name: "sda".into(), model: Some("Big HDD".into()), kind: DriveKind::Hdd, capacity_bytes: None },
            ]
        );
        let fans = fans(&root.join("hwmon"));
        let got: Vec<_> = fans.iter().map(|f| (f.label.as_str(), f.rpm)).collect();
        assert_eq!(got, [("thinkpad fan1", 2100), ("Aux", 0)]);
        fs::remove_dir_all(root).unwrap();
    }
}
