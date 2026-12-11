//! How numbers are shown: decimal units (1 GB = 10⁹ bytes), bytes per
//! second, degrees Celsius.

const UNITS: [&str; 6] = ["B", "kB", "MB", "GB", "TB", "PB"];

/// `1_500_000_000` → `"1.5 GB"`.
pub fn bytes(value: u64) -> String {
    scaled(value as f64, "")
}

/// `2_500_000.0` → `"2.5 MB/s"`.
pub fn rate(bytes_per_sec: f64) -> String {
    scaled(bytes_per_sec.max(0.0), "/s")
}

fn scaled(mut value: f64, suffix: &str) -> String {
    let mut unit = 0;
    while value >= 1000.0 && unit < UNITS.len() - 1 {
        value /= 1000.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{} {}{suffix}", value.round() as u64, UNITS[0])
    } else {
        format!("{value:.1} {}{suffix}", UNITS[unit])
    }
}

/// `37.46` → `"37%"`.
pub fn percent(value: f32) -> String {
    format!("{}%", value.round() as i64)
}

/// `68.4` → `"68 °C"`.
pub fn celsius(value: f32) -> String {
    format!("{} °C", value.round() as i64)
}

/// `4200` → `"4.20 GHz"`, `800` → `"800 MHz"`.
pub fn frequency(mhz: u64) -> String {
    if mhz >= 1000 { format!("{:.2} GHz", mhz as f64 / 1000.0) } else { format!("{mhz} MHz") }
}

/// `5400` → `"1 giờ 30 phút"`, `600` → `"10 phút"`.
pub fn duration(secs: u64) -> String {
    let hours = secs / 3600;
    let minutes = (secs % 3600) / 60;
    match (hours, minutes) {
        (0, m) => format!("{m} phút"),
        (h, 0) => format!("{h} giờ"),
        (h, m) => format!("{h} giờ {m} phút"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bytes_are_decimal() {
        assert_eq!(bytes(0), "0 B");
        assert_eq!(bytes(999), "999 B");
        assert_eq!(bytes(1000), "1.0 kB");
        assert_eq!(bytes(1_500_000_000), "1.5 GB");
        assert_eq!(bytes(2_000_000_000_000), "2.0 TB");
    }

    #[test]
    fn rates_are_bytes_per_second() {
        assert_eq!(rate(2_500_000.0), "2.5 MB/s");
        assert_eq!(rate(-1.0), "0 B/s");
    }

    #[test]
    fn small_formats() {
        assert_eq!(percent(37.5), "38%");
        assert_eq!(celsius(68.4), "68 °C");
        assert_eq!(frequency(4200), "4.20 GHz");
        assert_eq!(frequency(800), "800 MHz");
        assert_eq!(duration(5400), "1 giờ 30 phút");
        assert_eq!(duration(7200), "2 giờ");
        assert_eq!(duration(600), "10 phút");
    }
}
