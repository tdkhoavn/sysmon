//! One reading of every metric of the machine: a [`Sample`].
//!
//! A metric the hardware or OS does not report is `None` (or an empty list):
//! it is Unavailable, which is a normal state, not an error.

use std::time::Instant;

/// One reading of every metric of the machine at one moment.
#[derive(Debug, Clone, PartialEq)]
pub struct Sample {
    pub taken_at: Instant,
    pub cpu: Cpu,
    pub memory: Memory,
    pub gpus: Vec<Gpu>,
    /// `None` when the source cannot tell the physical Drives apart
    /// (Unavailable); `Some` of an empty list when the machine has none.
    pub drives: Option<Vec<Drive>>,
    pub volumes: Vec<Volume>,
    pub interfaces: Vec<NetworkInterface>,
    pub battery: Option<Battery>,
    pub fans: Vec<Fan>,
    pub processes: Vec<Process>,
}

impl Sample {
    /// An empty sample: everything Unavailable, zero usage.
    pub fn empty(taken_at: Instant) -> Self {
        Self {
            taken_at,
            cpu: Cpu::default(),
            memory: Memory::default(),
            gpus: Vec::new(),
            drives: None,
            volumes: Vec::new(),
            interfaces: Vec::new(),
            battery: None,
            fans: Vec::new(),
            processes: Vec::new(),
        }
    }

    /// This sample without its processes: what a History Window keeps.
    pub fn without_processes(&self) -> Self {
        Self { processes: Vec::new(), ..self.clone() }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Cpu {
    pub brand: String,
    /// Usage of all cores together, 0–100.
    pub usage_percent: f32,
    /// Usage of each logical core, 0–100.
    pub core_usage_percent: Vec<f32>,
    /// Average frequency of the cores.
    pub frequency_mhz: Option<u64>,
    pub temperature_c: Option<f32>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Memory {
    pub total_bytes: u64,
    pub used_bytes: u64,
    pub swap_total_bytes: u64,
    pub swap_used_bytes: u64,
}

impl Memory {
    pub fn usage_percent(&self) -> f32 {
        percent(self.used_bytes, self.total_bytes)
    }
    pub fn swap_usage_percent(&self) -> f32 {
        percent(self.swap_used_bytes, self.swap_total_bytes)
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Gpu {
    /// Stable identity across samples (the PCI address where known).
    pub id: String,
    pub name: String,
    pub usage_percent: Option<f32>,
    pub memory_used_bytes: Option<u64>,
    pub memory_total_bytes: Option<u64>,
    pub temperature_c: Option<f32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DriveKind {
    Ssd,
    Hdd,
    #[default]
    Unknown,
}

/// A physical storage device.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Drive {
    /// Kernel name, such as `nvme0n1` or `sda`.
    pub name: String,
    pub model: Option<String>,
    pub kind: DriveKind,
    pub capacity_bytes: Option<u64>,
    pub read_bytes_per_sec: f64,
    pub write_bytes_per_sec: f64,
}

/// A mounted file system.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Volume {
    pub mount_point: String,
    pub file_system: String,
    pub total_bytes: u64,
    pub available_bytes: u64,
}

impl Volume {
    pub fn used_bytes(&self) -> u64 {
        self.total_bytes.saturating_sub(self.available_bytes)
    }
    pub fn usage_percent(&self) -> f32 {
        percent(self.used_bytes(), self.total_bytes)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum InterfaceKind {
    /// Ethernet, Wi‑Fi.
    #[default]
    Physical,
    Vpn,
    /// Loopback, container and VM bridges: hidden by default.
    Virtual,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct NetworkInterface {
    pub name: String,
    pub kind: InterfaceKind,
    pub receive_bytes_per_sec: f64,
    pub transmit_bytes_per_sec: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BatteryState {
    Charging,
    Discharging,
    Full,
    Unknown,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Battery {
    /// 0–100.
    pub charge_percent: f32,
    pub state: BatteryState,
    /// Estimated time until empty (discharging) or full (charging).
    pub time_remaining_secs: Option<u64>,
    /// Battery Wear: full capacity now over design capacity, 0–100.
    pub wear_percent: Option<f32>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Fan {
    pub label: String,
    pub rpm: u32,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Process {
    pub pid: u32,
    pub name: String,
    pub user: Option<String>,
    /// Share of the whole CPU (all cores), 0–100.
    pub cpu_percent: f32,
    pub memory_bytes: u64,
    pub disk_read_bytes_per_sec: f64,
    pub disk_write_bytes_per_sec: f64,
    /// Only the current user's processes may be killed.
    pub owned_by_current_user: bool,
}

pub(crate) fn percent(part: u64, whole: u64) -> f32 {
    if whole == 0 { 0.0 } else { (part as f64 / whole as f64 * 100.0) as f32 }
}
