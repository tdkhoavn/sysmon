use std::collections::VecDeque;
use std::time::Instant;

use super::SampleSource;
use crate::sample::*;

/// Plays back scripted Samples, then repeats the last one: for tests and
/// for running the UI without real hardware.
pub struct FakeSource {
    queue: VecDeque<Sample>,
    last: Sample,
}

impl FakeSource {
    pub fn new(samples: impl IntoIterator<Item = Sample>) -> Self {
        let queue: VecDeque<Sample> = samples.into_iter().collect();
        let last = queue.front().cloned().unwrap_or_else(|| Sample::empty(Instant::now()));
        Self { queue, last }
    }

    /// A believable machine with one of everything, for UI tests.
    pub fn demo() -> Self {
        Self::new([demo_sample()])
    }
}

impl SampleSource for FakeSource {
    fn sample(&mut self) -> Sample {
        if let Some(next) = self.queue.pop_front() {
            self.last = next;
        }
        Sample { taken_at: Instant::now(), ..self.last.clone() }
    }
}

pub fn demo_sample() -> Sample {
    let gb = 1_000_000_000;
    Sample {
        taken_at: Instant::now(),
        cpu: Cpu {
            brand: "Demo CPU 8-Core".into(),
            usage_percent: 37.0,
            core_usage_percent: vec![30.0, 45.0, 20.0, 60.0, 35.0, 25.0, 40.0, 41.0],
            frequency_mhz: Some(4200),
            temperature_c: Some(68.0),
        },
        memory: Memory {
            total_bytes: 32 * gb,
            used_bytes: 19 * gb,
            swap_total_bytes: 8 * gb,
            swap_used_bytes: gb / 2,
        },
        gpus: vec![Gpu {
            id: "0000:01:00.0".into(),
            name: "Demo GPU".into(),
            usage_percent: Some(12.0),
            memory_used_bytes: Some(2 * gb),
            memory_total_bytes: Some(8 * gb),
            temperature_c: Some(55.0),
        }],
        drives: Some(vec![
            Drive {
                name: "nvme0n1".into(),
                model: Some("Demo NVMe".into()),
                kind: DriveKind::Ssd,
                capacity_bytes: Some(1000 * gb),
                read_bytes_per_sec: 12_000_000.0,
                write_bytes_per_sec: 3_000_000.0,
            },
            Drive {
                name: "sda".into(),
                model: Some("Demo HDD".into()),
                kind: DriveKind::Hdd,
                capacity_bytes: Some(4000 * gb),
                read_bytes_per_sec: 0.0,
                write_bytes_per_sec: 0.0,
            },
        ]),
        volumes: vec![
            Volume { mount_point: "/".into(), file_system: "ext4".into(), total_bytes: 500 * gb, available_bytes: 210 * gb },
            Volume { mount_point: "/home".into(), file_system: "ext4".into(), total_bytes: 4000 * gb, available_bytes: 3100 * gb },
        ],
        interfaces: vec![
            NetworkInterface { name: "wlan0".into(), kind: InterfaceKind::Physical, receive_bytes_per_sec: 2_000_000.0, transmit_bytes_per_sec: 100_000.0 },
            NetworkInterface { name: "docker0".into(), kind: InterfaceKind::Virtual, receive_bytes_per_sec: 0.0, transmit_bytes_per_sec: 0.0 },
        ],
        battery: Some(Battery { charge_percent: 82.0, state: BatteryState::Discharging, time_remaining_secs: Some(3 * 3600 + 20 * 60), wear_percent: Some(91.0) }),
        fans: vec![Fan { label: "CPU Fan".into(), rpm: 1450 }],
        processes: vec![
            Process { pid: 1, name: "systemd".into(), user: Some("root".into()), cpu_percent: 0.1, memory_bytes: 12_000_000, owned_by_current_user: false, ..Default::default() },
            Process { pid: 4242, name: "firefox".into(), user: Some("demo".into()), cpu_percent: 14.5, memory_bytes: 1_800_000_000, disk_read_bytes_per_sec: 50_000.0, owned_by_current_user: true, ..Default::default() },
            Process { pid: 5151, name: "code".into(), user: Some("demo".into()), cpu_percent: 6.2, memory_bytes: 900_000_000, owned_by_current_user: true, ..Default::default() },
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plays_back_then_repeats_the_last() {
        let mut a = Sample::empty(Instant::now());
        a.cpu.usage_percent = 1.0;
        let mut b = a.clone();
        b.cpu.usage_percent = 2.0;
        let mut src = FakeSource::new([a, b]);
        let usages: Vec<f32> = (0..4).map(|_| src.sample().cpu.usage_percent).collect();
        assert_eq!(usages, [1.0, 2.0, 2.0, 2.0]);
    }
}
