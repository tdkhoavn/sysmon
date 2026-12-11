//! Every Vietnamese text the UI shows, in one place for a later translation.

use sysmon_core::alerts::{Alert, AlertMetric};
use sysmon_core::sample::{BatteryState, DriveKind, InterfaceKind};
use sysmon_core::units;

pub const APP_NAME: &str = "Giám sát hệ thống";

pub const TAB_PERFORMANCE: &str = "Hiệu năng";
pub const TAB_PROCESSES: &str = "Tiến trình";
pub const SETTINGS: &str = "Cài đặt";

pub const UNAVAILABLE: &str = "Không có dữ liệu";
pub const LOADING: &str = "Đang đọc số liệu…";

pub const CPU: &str = "CPU";
pub const MEMORY: &str = "RAM";
pub const SWAP: &str = "Swap";
pub const GPU: &str = "GPU";
pub const DRIVES: &str = "Ổ đĩa";
pub const VOLUMES: &str = "Phân vùng";
pub const BATTERY: &str = "Pin";
pub const FANS: &str = "Quạt";

pub const USAGE: &str = "Sử dụng";
pub const CORE: &str = "Nhân";
pub const CORES: &str = "Số luồng";
pub const FREQUENCY: &str = "Tần số";
pub const TEMPERATURE: &str = "Nhiệt độ";
pub const USED: &str = "Đã dùng";
pub const TOTAL: &str = "Tổng";
pub const FREE: &str = "Còn trống";
pub const VRAM: &str = "Bộ nhớ GPU";
pub const KIND: &str = "Loại";
pub const CAPACITY: &str = "Dung lượng";
pub const READ: &str = "Đọc";
pub const WRITE: &str = "Ghi";
pub const DOWNLOAD: &str = "Tải xuống";
pub const UPLOAD: &str = "Tải lên";
pub const CHARGE: &str = "Mức pin";
pub const STATE: &str = "Trạng thái";
pub const TIME_LEFT: &str = "Thời gian còn lại";
pub const WEAR: &str = "Dung lượng so với thiết kế";
pub const LAST_60S: &str = "60 giây gần nhất";

pub const SEARCH_PROCESSES: &str = "Tìm theo tên…";
pub const COL_NAME: &str = "Tên";
pub const COL_PID: &str = "PID";
pub const COL_USER: &str = "Người dùng";
pub const COL_CPU: &str = "CPU";
pub const COL_MEMORY: &str = "RAM";
pub const COL_DISK: &str = "Đọc/ghi đĩa";
pub const KILL: &str = "Kết thúc tiến trình";
pub const KILL_CANCEL: &str = "Hủy";
pub const KILL_NOT_OWNED: &str = "Chỉ kết thúc được tiến trình của bạn.";
pub const KILL_NOT_FOUND: &str = "Tiến trình đã kết thúc.";
pub const KILL_FAILED: &str = "Hệ điều hành không cho kết thúc tiến trình này.";

pub const SAMPLING_INTERVAL: &str = "Tần suất cập nhật";
pub const SHOW_ALL_INTERFACES: &str = "Hiện tất cả card mạng (kể cả card ảo)";
pub const LAUNCH_AT_LOGIN: &str = "Khởi động cùng hệ thống";
pub const LAUNCH_AT_LOGIN_FAILED: &str = "Không bật/tắt được khởi động cùng hệ thống.";
pub const ALERTS: &str = "Cảnh báo";
pub const THRESHOLD: &str = "Ngưỡng";
pub const SUSTAIN: &str = "Kéo dài (giây)";
pub const COOLDOWN_NOTE: &str = "Mỗi cảnh báo không lặp lại trong 5 phút.";

pub const TRAY_OPEN: &str = "Mở cửa sổ";
pub const TRAY_QUIT: &str = "Thoát";

pub fn interval(ms: u64) -> String {
    if ms.is_multiple_of(1000) { format!("{} giây", ms / 1000) } else { format!("{:.1} giây", ms as f64 / 1000.0).replace('.', ",") }
}

pub fn core(i: usize) -> String {
    format!("{CORE} {i}")
}

pub fn drive_kind(kind: DriveKind) -> &'static str {
    match kind {
        DriveKind::Ssd => "SSD",
        DriveKind::Hdd => "HDD",
        DriveKind::Unknown => "Ổ đĩa",
    }
}

pub fn interface_kind(kind: InterfaceKind) -> &'static str {
    match kind {
        InterfaceKind::Physical => "Card mạng",
        InterfaceKind::Vpn => "VPN",
        InterfaceKind::Virtual => "Card ảo",
    }
}

pub fn battery_state(state: BatteryState) -> &'static str {
    match state {
        BatteryState::Charging => "Đang sạc",
        BatteryState::Discharging => "Đang dùng pin",
        BatteryState::Full => "Đầy",
        BatteryState::Unknown => "Không rõ",
    }
}

pub fn metric(metric: AlertMetric) -> &'static str {
    match metric {
        AlertMetric::CpuUsage => "CPU quá tải (%)",
        AlertMetric::MemoryUsage => "RAM sắp đầy (%)",
        AlertMetric::VolumeFull => "Phân vùng sắp đầy (%)",
        AlertMetric::CpuTemperature => "CPU quá nóng (°C)",
        AlertMetric::GpuTemperature => "GPU quá nóng (°C)",
        AlertMetric::BatteryLow => "Pin yếu (%)",
    }
}

/// The system notification for an Alert: (title, body).
pub fn alert(alert: &Alert) -> (String, String) {
    let value = |v: f64| match alert.metric {
        AlertMetric::CpuTemperature | AlertMetric::GpuTemperature => units::celsius(v as f32),
        _ => units::percent(v as f32),
    };
    let (title, what) = match alert.metric {
        AlertMetric::CpuUsage => ("CPU quá tải", "CPU đang dùng".to_owned()),
        AlertMetric::MemoryUsage => ("RAM sắp đầy", "RAM đang dùng".to_owned()),
        AlertMetric::VolumeFull => ("Phân vùng sắp đầy", format!("{} đã dùng", alert.subject)),
        AlertMetric::CpuTemperature => ("CPU quá nóng", "Nhiệt độ CPU là".to_owned()),
        AlertMetric::GpuTemperature => ("GPU quá nóng", format!("Nhiệt độ {} là", alert.subject)),
        AlertMetric::BatteryLow => ("Pin yếu", "Pin còn".to_owned()),
    };
    (title.to_owned(), format!("{what} {} (ngưỡng {}).", value(alert.value), value(alert.threshold)))
}

pub fn tray_summary(cpu: f32, memory: f32) -> String {
    format!("CPU {} · RAM {}", units::percent(cpu), units::percent(memory))
}
