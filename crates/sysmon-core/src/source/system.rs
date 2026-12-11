//! Samples of this machine, through `sysinfo` and, on Linux, `/proc` and
//! `/sys` directly (ADR 0001).

use std::collections::{HashMap, HashSet};
use std::time::Instant;

use sysinfo::{
    Components, CpuRefreshKind, Disks, Gpus, MemoryRefreshKind, Networks, Pid, ProcessRefreshKind,
    ProcessesToUpdate, RefreshKind, System, Uid, UpdateKind, Users,
};

use super::SampleSource;
use crate::interfaces;
use crate::sample::*;

/// File systems that are not storage the user cares about.
const PSEUDO_FILE_SYSTEMS: &[&str] = &["squashfs", "overlay", "tmpfs", "devtmpfs", "efivarfs", "ramfs", "autofs"];

/// How many samples between two refreshes of the list of users.
const USERS_REFRESH_EVERY: u32 = 60;

pub struct SystemSource {
    system: System,
    disks: Disks,
    networks: Networks,
    components: Components,
    gpus: Gpus,
    users: Users,
    users_age: u32,
    batteries: Option<starship_battery::Manager>,
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    nvml: Option<nvml_wrapper::Nvml>,
    #[cfg(target_os = "linux")]
    last_io: HashMap<String, super::linux::IoTotals>,
    current_uid: Option<Uid>,
    last_at: Instant,
}

/// What is read of each process. Not its threads: `nothing()` lists them by
/// default, which on Linux reads `/proc/<pid>/task/*` too, ten times the
/// processes on a desktop, for rows the Process list never shows.
fn process_refresh() -> ProcessRefreshKind {
    ProcessRefreshKind::nothing()
        .without_tasks()
        .with_cpu()
        .with_memory()
        .with_disk_usage()
        .with_user(UpdateKind::OnlyIfNotSet)
}

impl SystemSource {
    pub fn new() -> Result<Self, sysinfo::Error> {
        let mut system = System::new_with_specifics(
            RefreshKind::nothing()
                .with_cpu(CpuRefreshKind::everything())
                .with_memory(MemoryRefreshKind::everything()),
        )?;
        system.refresh_processes_specifics(ProcessesToUpdate::All, true, process_refresh());
        let current_uid = sysinfo::get_current_pid()
            .ok()
            .and_then(|pid| system.process(pid))
            .and_then(|p| p.user_id().cloned());
        Ok(Self {
            system,
            disks: Disks::new_with_refreshed_list()?,
            networks: Networks::new_with_refreshed_list()?,
            components: Components::new_with_refreshed_list()?,
            gpus: Gpus::new_with_refreshed_list()?,
            users: Users::new_with_refreshed_list()?,
            users_age: 0,
            batteries: starship_battery::Manager::new().ok(),
            #[cfg(any(target_os = "linux", target_os = "windows"))]
            nvml: nvml_wrapper::Nvml::init().ok(),
            #[cfg(target_os = "linux")]
            last_io: super::linux::read_diskstats(),
            current_uid,
            last_at: Instant::now(),
        })
    }

    fn cpu(&mut self) -> Cpu {
        self.system.refresh_cpu_specifics(CpuRefreshKind::everything());
        let cpus = self.system.cpus();
        let frequency_mhz = if cpus.is_empty() {
            None
        } else {
            Some(cpus.iter().map(|c| c.frequency()).sum::<u64>() / cpus.len() as u64).filter(|&f| f > 0)
        };
        Cpu {
            brand: cpus.first().map(|c| c.brand().trim().to_owned()).unwrap_or_default(),
            usage_percent: self.system.global_cpu_usage(),
            core_usage_percent: cpus.iter().map(|c| c.usage()).collect(),
            frequency_mhz,
            temperature_c: cpu_temperature(&self.components),
        }
    }

    fn memory(&mut self) -> Memory {
        self.system.refresh_memory();
        Memory {
            total_bytes: self.system.total_memory(),
            used_bytes: self.system.used_memory(),
            swap_total_bytes: self.system.total_swap(),
            swap_used_bytes: self.system.used_swap(),
        }
    }

    fn processes(&mut self, elapsed: f64) -> Vec<Process> {
        self.system.refresh_processes_specifics(ProcessesToUpdate::All, true, process_refresh());
        self.users_age += 1;
        if self.users_age >= USERS_REFRESH_EVERY {
            self.users.refresh();
            self.users_age = 0;
        }
        let cores = self.system.cpus().len().max(1) as f32;
        self.system
            .processes()
            .values()
            .filter(|p| p.thread_kind().is_none())
            .map(|p| {
                let disk = p.disk_usage();
                let uid = p.user_id();
                Process {
                    pid: p.pid().as_u32(),
                    name: p.name().to_string_lossy().into_owned(),
                    user: uid.and_then(|u| self.users.get_user_by_id(u)).map(|u| u.name().to_owned()),
                    cpu_percent: p.cpu_usage() / cores,
                    memory_bytes: p.memory(),
                    disk_read_bytes_per_sec: disk.read_bytes as f64 / elapsed,
                    disk_write_bytes_per_sec: disk.written_bytes as f64 / elapsed,
                    owned_by_current_user: uid.is_some() && uid == self.current_uid.as_ref(),
                }
            })
            .collect()
    }

    fn volumes(&mut self) -> Vec<Volume> {
        self.disks.refresh(true);
        let mut seen = HashSet::new();
        let mut volumes: Vec<Volume> = self
            .disks
            .iter()
            .filter_map(|d| {
                let mount_point = d.mount_point().to_string_lossy().into_owned();
                let file_system = d.file_system().to_string_lossy().into_owned();
                let pseudo = PSEUDO_FILE_SYSTEMS.contains(&file_system.as_str()) || mount_point.starts_with("/snap/");
                if pseudo || d.total_space() == 0 || !seen.insert(mount_point.clone()) {
                    return None;
                }
                Some(Volume { mount_point, file_system, total_bytes: d.total_space(), available_bytes: d.available_space() })
            })
            .collect();
        volumes.sort_by(|a, b| a.mount_point.cmp(&b.mount_point));
        volumes
    }

    fn interfaces(&mut self, elapsed: f64) -> Vec<NetworkInterface> {
        self.networks.refresh(true);
        let mut list: Vec<NetworkInterface> = self
            .networks
            .iter()
            .map(|(name, data)| {
                let name = name.to_string_lossy().into_owned();
                #[cfg(target_os = "linux")]
                let has_device = Some(super::linux::interface_has_device(&name));
                #[cfg(not(target_os = "linux"))]
                let has_device = None;
                NetworkInterface {
                    kind: interfaces::classify(&name, has_device),
                    name,
                    receive_bytes_per_sec: data.received() as f64 / elapsed,
                    transmit_bytes_per_sec: data.transmitted() as f64 / elapsed,
                }
            })
            .collect();
        list.sort_by(|a, b| (a.kind as u8, &a.name).cmp(&(b.kind as u8, &b.name)));
        list
    }

    fn gpus(&mut self) -> Vec<Gpu> {
        self.gpus.refresh(true);
        #[allow(unused_mut)]
        let mut temps: HashMap<String, f32> = HashMap::new();
        #[cfg(target_os = "linux")]
        temps.extend(super::linux::gpu_temperatures(std::path::Path::new("/sys/class/hwmon")));
        #[cfg(any(target_os = "linux", target_os = "windows"))]
        if let Some(nvml) = &self.nvml {
            temps.extend(nvidia_temperatures(nvml));
        }
        self.gpus
            .iter()
            .enumerate()
            .map(|(i, g)| {
                let pci = g.pci();
                let id = if pci.domain == u32::MAX {
                    format!("gpu{i}")
                } else {
                    pci_address(pci.domain, pci.bus, pci.device, pci.function)
                };
                let name = match (g.vendor(), g.model()) {
                    (_, Some(model)) => model.to_owned(),
                    (Some(vendor), None) => vendor.to_owned(),
                    (None, None) => format!("GPU {}", i + 1),
                };
                Gpu {
                    temperature_c: temps.get(&id).copied(),
                    id,
                    name,
                    usage_percent: g.usage(),
                    memory_used_bytes: g.used_memory(),
                    memory_total_bytes: g.total_memory(),
                }
            })
            .collect()
    }

    #[cfg(target_os = "linux")]
    fn drives(&mut self, elapsed: f64) -> Vec<Drive> {
        let io = super::linux::read_diskstats();
        let drives = super::linux::block_devices(std::path::Path::new("/sys/block"))
            .into_iter()
            .map(|dev| {
                let now = io.get(&dev.name).copied().unwrap_or_default();
                let before = self.last_io.get(&dev.name).copied().unwrap_or(now);
                Drive {
                    read_bytes_per_sec: now.read_bytes.saturating_sub(before.read_bytes) as f64 / elapsed,
                    write_bytes_per_sec: now.written_bytes.saturating_sub(before.written_bytes) as f64 / elapsed,
                    name: dev.name,
                    model: dev.model,
                    kind: dev.kind,
                    capacity_bytes: dev.capacity_bytes,
                }
            })
            .collect();
        self.last_io = io;
        drives
    }

    /// Off Linux: one Drive per device name among the mounted disks, with
    /// what `sysinfo` reads of it (best effort, ADR 0001). Call after
    /// [`Self::volumes`], which refreshes the disks.
    #[cfg(not(target_os = "linux"))]
    fn drives(&mut self, elapsed: f64) -> Vec<Drive> {
        use sysinfo::DiskKind;
        let mut by_name: std::collections::BTreeMap<String, Drive> = Default::default();
        for d in self.disks.iter() {
            let name = d.name().to_string_lossy().into_owned();
            let usage = d.usage();
            let drive = by_name.entry(name.clone()).or_insert_with(|| Drive {
                name,
                kind: match d.kind() {
                    DiskKind::SSD => DriveKind::Ssd,
                    DiskKind::HDD => DriveKind::Hdd,
                    _ => DriveKind::Unknown,
                },
                ..Default::default()
            });
            drive.read_bytes_per_sec += usage.read_bytes as f64 / elapsed;
            drive.write_bytes_per_sec += usage.written_bytes as f64 / elapsed;
        }
        by_name.into_values().collect()
    }

    fn battery(&self) -> Option<Battery> {
        use starship_battery::units::{ratio::percent, time::second};
        let manager = self.batteries.as_ref()?;
        let battery = manager.batteries().ok()?.flatten().next()?;
        let state = match battery.state() {
            starship_battery::State::Charging => BatteryState::Charging,
            starship_battery::State::Discharging => BatteryState::Discharging,
            starship_battery::State::Full => BatteryState::Full,
            _ => BatteryState::Unknown,
        };
        let time = match state {
            BatteryState::Discharging => battery.time_to_empty(),
            BatteryState::Charging => battery.time_to_full(),
            _ => None,
        };
        let wear = battery.state_of_health().get::<percent>();
        Some(Battery {
            charge_percent: battery.state_of_charge().get::<percent>(),
            state,
            time_remaining_secs: time.map(|t| t.get::<second>() as u64),
            wear_percent: (wear.is_finite() && wear > 0.0).then_some(wear),
        })
    }

    fn fans(&self) -> Vec<Fan> {
        #[cfg(target_os = "linux")]
        return super::linux::fans(std::path::Path::new("/sys/class/hwmon"));
        #[cfg(not(target_os = "linux"))]
        Vec::new()
    }
}

impl SampleSource for SystemSource {
    fn sample(&mut self) -> Sample {
        let now = Instant::now();
        let elapsed = now.duration_since(self.last_at).as_secs_f64().max(0.001);
        self.last_at = now;
        self.components.refresh(false);
        let volumes = self.volumes();
        Sample {
            taken_at: now,
            cpu: self.cpu(),
            memory: self.memory(),
            gpus: self.gpus(),
            drives: self.drives(elapsed),
            volumes,
            interfaces: self.interfaces(elapsed),
            battery: self.battery(),
            fans: self.fans(),
            processes: self.processes(elapsed),
        }
    }
}

/// The CPU's package temperature among the sensors, by the labels the
/// common drivers give it.
fn cpu_temperature(components: &Components) -> Option<f32> {
    const PREFERRED: &[&str] = &["Package id 0", "Tctl", "Tdie", "CPU Package", "cpu_thermal", "PECI CPU"];
    const ANY_CPU: &[&str] = &["coretemp", "k10temp", "zenpower", "cpu", "CPU"];
    let temp = |labels: &[&str]| {
        components
            .iter()
            .filter(|c| labels.iter().any(|l| c.label().contains(l)))
            .filter_map(|c| c.temperature())
            .find(|t| t.is_finite() && *t > 0.0)
    };
    temp(PREFERRED).or_else(|| temp(ANY_CPU))
}

/// `0000:01:00.0`, as Linux names PCI devices.
pub(crate) fn pci_address(domain: u32, bus: u32, device: u32, function: u32) -> String {
    format!("{domain:04x}:{bus:02x}:{device:02x}.{function:x}")
}

/// NVML's bus id (`00000000:01:00.0`) as [`pci_address`] writes it.
pub(crate) fn normalize_nvml_bus_id(bus_id: &str) -> Option<String> {
    let (domain, rest) = bus_id.trim().split_once(':')?;
    let (bus, rest) = rest.split_once(':')?;
    let (device, function) = rest.split_once('.')?;
    let hex = |s: &str| u32::from_str_radix(s, 16).ok();
    Some(pci_address(hex(domain)?, hex(bus)?, hex(device)?, hex(function)?))
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
fn nvidia_temperatures(nvml: &nvml_wrapper::Nvml) -> HashMap<String, f32> {
    use nvml_wrapper::enum_wrappers::device::TemperatureSensor;
    let count = nvml.device_count().unwrap_or(0);
    (0..count)
        .filter_map(|i| {
            let device = nvml.device_by_index(i).ok()?;
            let id = normalize_nvml_bus_id(&device.pci_info().ok()?.bus_id)?;
            let temp = device.temperature(TemperatureSensor::Gpu).ok()?;
            Some((id, temp as f32))
        })
        .collect()
}

/// Why a Process could not be killed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KillError {
    /// Gone already.
    NotFound,
    /// Another user's: the app never asks for root.
    NotOwned,
    /// The OS refused.
    Failed,
}

/// Kills the current user's Process `pid`.
pub fn kill_process(pid: u32) -> Result<(), KillError> {
    let mut system = System::new().map_err(|_| KillError::Failed)?;
    let refresh = ProcessRefreshKind::nothing().with_user(UpdateKind::Always);
    let me = sysinfo::get_current_pid().map_err(|_| KillError::Failed)?;
    let target = Pid::from_u32(pid);
    system.refresh_processes_specifics(ProcessesToUpdate::Some(&[me, target]), true, refresh);
    let my_uid = system.process(me).and_then(|p| p.user_id()).cloned();
    let process = system.process(target).ok_or(KillError::NotFound)?;
    if my_uid.is_none() || process.user_id() != my_uid.as_ref() {
        return Err(KillError::NotOwned);
    }
    if process.kill() { Ok(()) } else { Err(KillError::Failed) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pci_addresses_match_between_sources() {
        assert_eq!(pci_address(0, 1, 0, 0), "0000:01:00.0");
        assert_eq!(normalize_nvml_bus_id("00000000:01:00.0").as_deref(), Some("0000:01:00.0"));
        assert_eq!(normalize_nvml_bus_id("0000:0A:00.1").as_deref(), Some("0000:0a:00.1"));
        assert_eq!(normalize_nvml_bus_id("garbage"), None);
    }

    /// Reads this machine: every call must work, whatever it has.
    #[test]
    fn samples_this_machine() {
        let mut src = SystemSource::new().expect("sysinfo");
        std::thread::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL);
        let s = src.sample();
        assert!(!s.cpu.core_usage_percent.is_empty());
        assert!(s.memory.total_bytes > 0);
        assert!(!s.processes.is_empty());
        assert!(s.processes.iter().any(|p| p.owned_by_current_user));
    }

    #[test]
    fn cannot_kill_what_is_not_ours() {
        assert_eq!(kill_process(u32::MAX - 1), Err(KillError::NotFound));
        #[cfg(unix)]
        assert_eq!(kill_process(1), Err(KillError::NotOwned));
    }
}
