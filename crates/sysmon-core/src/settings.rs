//! The user's settings, saved to a TOML file between runs.

use std::path::{Path, PathBuf};
use std::time::Duration;
use std::{fs, io};

use serde::{Deserialize, Serialize};

use crate::alerts::{AlertMetric, AlertRule};

/// The Sampling Intervals the user may choose, in milliseconds.
pub const SAMPLING_INTERVALS_MS: [u64; 4] = [500, 1000, 2000, 5000];
pub const DEFAULT_SAMPLING_INTERVAL_MS: u64 = 1000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub sampling_interval_ms: u64,
    /// Also show loopback, container and VM Network Interfaces.
    pub show_all_interfaces: bool,
    pub launch_at_login: bool,
    pub alert_rules: Vec<AlertRule>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            sampling_interval_ms: DEFAULT_SAMPLING_INTERVAL_MS,
            show_all_interfaces: false,
            launch_at_login: false,
            alert_rules: AlertRule::defaults(),
        }
    }
}

impl Settings {
    pub fn sampling_interval(&self) -> Duration {
        Duration::from_millis(self.sampling_interval_ms)
    }

    pub fn rule(&self, metric: AlertMetric) -> Option<&AlertRule> {
        self.alert_rules.iter().find(|r| r.metric == metric)
    }

    pub fn rule_mut(&mut self, metric: AlertMetric) -> Option<&mut AlertRule> {
        self.alert_rules.iter_mut().find(|r| r.metric == metric)
    }

    /// Parses settings, repairing what an older or hand-edited file got
    /// wrong: an interval not offered, a rule missing or repeated.
    pub fn from_toml(text: &str) -> Result<Self, toml::de::Error> {
        let mut settings: Settings = toml::from_str(text)?;
        settings.normalize();
        Ok(settings)
    }

    pub fn to_toml(&self) -> String {
        toml::to_string_pretty(self).expect("settings serialize")
    }

    fn normalize(&mut self) {
        if !SAMPLING_INTERVALS_MS.contains(&self.sampling_interval_ms) {
            self.sampling_interval_ms = DEFAULT_SAMPLING_INTERVAL_MS;
        }
        let mut rules = Vec::with_capacity(AlertMetric::ALL.len());
        for metric in AlertMetric::ALL {
            let rule = self
                .alert_rules
                .iter()
                .find(|r| r.metric == metric)
                .cloned()
                .unwrap_or_else(|| AlertRule::default_for(metric));
            rules.push(rule);
        }
        self.alert_rules = rules;
    }

    /// Reads the settings at `path`; defaults when it is missing or unreadable.
    pub fn load(path: &Path) -> Self {
        fs::read_to_string(path)
            .ok()
            .and_then(|text| Self::from_toml(&text).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        // Write then rename, so a crash never leaves half a file.
        let tmp = path.with_extension("toml.tmp");
        fs::write(&tmp, self.to_toml())?;
        fs::rename(tmp, path)
    }

    /// `~/.config/sysmon/settings.toml` on Linux, the platform's equivalent
    /// elsewhere.
    pub fn default_path() -> Option<PathBuf> {
        dirs::config_dir().map(|d| d.join("sysmon").join("settings.toml"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips() {
        let mut s = Settings { sampling_interval_ms: 2000, ..Settings::default() };
        s.rule_mut(AlertMetric::CpuUsage).unwrap().threshold = 80.0;
        assert_eq!(Settings::from_toml(&s.to_toml()).unwrap(), s);
    }

    #[test]
    fn repairs_partial_files() {
        let s = Settings::from_toml(
            r#"
            sampling_interval_ms = 1234
            [[alert_rules]]
            metric = "battery_low"
            enabled = false
            threshold = 20.0
            sustain_secs = 0
            cooldown_secs = 60
            "#,
        )
        .unwrap();
        assert_eq!(s.sampling_interval_ms, DEFAULT_SAMPLING_INTERVAL_MS);
        assert_eq!(s.alert_rules.len(), 6);
        let battery = s.rule(AlertMetric::BatteryLow).unwrap();
        assert!(!battery.enabled);
        assert_eq!(battery.threshold, 20.0);
        assert_eq!(s.rule(AlertMetric::CpuUsage), Some(&AlertRule::default_for(AlertMetric::CpuUsage)));
    }

    #[test]
    fn missing_or_corrupt_file_gives_defaults() {
        let dir = std::env::temp_dir().join(format!("sysmon-test-{}", std::process::id()));
        let path = dir.join("settings.toml");
        assert_eq!(Settings::load(&path), Settings::default());
        fs::create_dir_all(&dir).unwrap();
        fs::write(&path, "not = [valid").unwrap();
        assert_eq!(Settings::load(&path), Settings::default());
        let s = Settings { launch_at_login: true, ..Settings::default() };
        s.save(&path).unwrap();
        assert_eq!(Settings::load(&path), s);
        fs::remove_dir_all(dir).unwrap();
    }
}
