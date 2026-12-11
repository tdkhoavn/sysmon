//! Alert Rules and their evaluation against Samples.
//!
//! An Alert Rule fires an Alert when its metric stays past its Threshold
//! for its Sustain Duration, and then not again for its Cooldown.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::sample::{BatteryState, Sample};

/// What an Alert Rule watches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AlertMetric {
    CpuUsage,
    MemoryUsage,
    /// Per Volume: percent of its capacity in use.
    VolumeFull,
    CpuTemperature,
    /// Per GPU.
    GpuTemperature,
    /// Battery charge, only while discharging.
    BatteryLow,
}

impl AlertMetric {
    pub const ALL: [AlertMetric; 6] = [
        AlertMetric::CpuUsage,
        AlertMetric::MemoryUsage,
        AlertMetric::VolumeFull,
        AlertMetric::CpuTemperature,
        AlertMetric::GpuTemperature,
        AlertMetric::BatteryLow,
    ];

    /// Whether the metric breaches by falling below the Threshold.
    pub fn breaches_below(self) -> bool {
        matches!(self, AlertMetric::BatteryLow)
    }

    /// The metric's current values, one per subject (a Volume's mount point,
    /// a GPU's name; empty for machine-wide metrics). Unavailable values
    /// are left out.
    pub fn readings(self, sample: &Sample) -> Vec<(String, f64)> {
        let one = |v: f64| vec![(String::new(), v)];
        match self {
            AlertMetric::CpuUsage => one(sample.cpu.usage_percent as f64),
            AlertMetric::MemoryUsage if sample.memory.total_bytes > 0 => {
                one(sample.memory.usage_percent() as f64)
            }
            AlertMetric::MemoryUsage => Vec::new(),
            AlertMetric::VolumeFull => sample
                .volumes
                .iter()
                .filter(|v| v.total_bytes > 0)
                .map(|v| (v.mount_point.clone(), v.usage_percent() as f64))
                .collect(),
            AlertMetric::CpuTemperature => {
                sample.cpu.temperature_c.map(|t| one(t as f64)).unwrap_or_default()
            }
            AlertMetric::GpuTemperature => sample
                .gpus
                .iter()
                .filter_map(|g| g.temperature_c.map(|t| (g.name.clone(), t as f64)))
                .collect(),
            AlertMetric::BatteryLow => sample
                .battery
                .as_ref()
                .filter(|b| b.state == BatteryState::Discharging)
                .map(|b| one(b.charge_percent as f64))
                .unwrap_or_default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AlertRule {
    pub metric: AlertMetric,
    pub enabled: bool,
    pub threshold: f64,
    pub sustain_secs: u64,
    pub cooldown_secs: u64,
}

pub const DEFAULT_COOLDOWN_SECS: u64 = 5 * 60;

impl AlertRule {
    pub fn default_for(metric: AlertMetric) -> Self {
        let (threshold, sustain_secs) = match metric {
            AlertMetric::CpuUsage => (90.0, 30),
            AlertMetric::MemoryUsage => (90.0, 30),
            AlertMetric::VolumeFull => (90.0, 0),
            AlertMetric::CpuTemperature => (90.0, 10),
            AlertMetric::GpuTemperature => (85.0, 10),
            AlertMetric::BatteryLow => (15.0, 0),
        };
        Self { metric, enabled: true, threshold, sustain_secs, cooldown_secs: DEFAULT_COOLDOWN_SECS }
    }

    pub fn defaults() -> Vec<Self> {
        AlertMetric::ALL.into_iter().map(Self::default_for).collect()
    }

    /// Whether `value` is past the Threshold (ignores `enabled`).
    pub fn is_breached_by(&self, value: f64) -> bool {
        if self.metric.breaches_below() { value < self.threshold } else { value > self.threshold }
    }

    pub fn sustain(&self) -> Duration {
        Duration::from_secs(self.sustain_secs)
    }

    pub fn cooldown(&self) -> Duration {
        Duration::from_secs(self.cooldown_secs)
    }
}

/// One firing of an Alert Rule.
#[derive(Debug, Clone, PartialEq)]
pub struct Alert {
    pub metric: AlertMetric,
    /// A Volume's mount point, a GPU's name; empty for machine-wide metrics.
    pub subject: String,
    pub value: f64,
    pub threshold: f64,
}

#[derive(Debug, Default)]
struct RuleState {
    breached_since: Option<Instant>,
    last_fired: Option<Instant>,
}

/// Remembers, per metric and subject, since when it is breached and when it
/// last fired.
#[derive(Debug, Default)]
pub struct AlertEvaluator {
    states: HashMap<(AlertMetric, String), RuleState>,
}

impl AlertEvaluator {
    pub fn new() -> Self {
        Self::default()
    }

    /// The Alerts `sample` fires at `now`.
    pub fn evaluate(&mut self, rules: &[AlertRule], sample: &Sample, now: Instant) -> Vec<Alert> {
        let mut alerts = Vec::new();
        for rule in rules {
            let readings = if rule.enabled { rule.metric.readings(sample) } else { Vec::new() };
            // Subjects that disappeared or are back to normal start over.
            let breached: Vec<&(String, f64)> =
                readings.iter().filter(|(_, v)| rule.is_breached_by(*v)).collect();
            for ((metric, subject), state) in self.states.iter_mut() {
                if *metric == rule.metric && !breached.iter().any(|(s, _)| s == subject) {
                    state.breached_since = None;
                }
            }
            for (subject, value) in breached {
                let state = self.states.entry((rule.metric, subject.clone())).or_default();
                let since = *state.breached_since.get_or_insert(now);
                let sustained = now.duration_since(since) >= rule.sustain();
                let cooled = state.last_fired.is_none_or(|t| now.duration_since(t) >= rule.cooldown());
                if sustained && cooled {
                    state.last_fired = Some(now);
                    alerts.push(Alert {
                        metric: rule.metric,
                        subject: subject.clone(),
                        value: *value,
                        threshold: rule.threshold,
                    });
                }
            }
        }
        alerts
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample::{Battery, Gpu, Volume};

    fn cpu(usage: f32) -> Sample {
        let mut s = Sample::empty(Instant::now());
        s.cpu.usage_percent = usage;
        s
    }

    fn rule(metric: AlertMetric) -> Vec<AlertRule> {
        vec![AlertRule::default_for(metric)]
    }

    #[test]
    fn defaults_match_the_design() {
        let rules = AlertRule::defaults();
        assert_eq!(rules.len(), 6);
        let cpu = &rules[0];
        assert_eq!((cpu.threshold, cpu.sustain_secs, cpu.cooldown_secs), (90.0, 30, 300));
        let gpu = AlertRule::default_for(AlertMetric::GpuTemperature);
        assert_eq!((gpu.threshold, gpu.sustain_secs), (85.0, 10));
    }

    #[test]
    fn a_short_spike_does_not_fire() {
        let rules = rule(AlertMetric::CpuUsage);
        let mut e = AlertEvaluator::new();
        let t0 = Instant::now();
        assert!(e.evaluate(&rules, &cpu(95.0), t0).is_empty());
        assert!(e.evaluate(&rules, &cpu(95.0), t0 + Duration::from_secs(10)).is_empty());
        assert!(e.evaluate(&rules, &cpu(40.0), t0 + Duration::from_secs(11)).is_empty());
        // The breach restarted: 30 s from t0 is not 30 s of breach.
        assert!(e.evaluate(&rules, &cpu(95.0), t0 + Duration::from_secs(20)).is_empty());
        assert!(e.evaluate(&rules, &cpu(95.0), t0 + Duration::from_secs(31)).is_empty());
    }

    #[test]
    fn a_sustained_breach_fires_once_per_cooldown() {
        let rules = rule(AlertMetric::CpuUsage);
        let mut e = AlertEvaluator::new();
        let t0 = Instant::now();
        let at = |s| t0 + Duration::from_secs(s);
        assert!(e.evaluate(&rules, &cpu(95.0), at(0)).is_empty());
        let fired = e.evaluate(&rules, &cpu(95.0), at(30));
        assert_eq!(fired.len(), 1);
        assert_eq!(fired[0].metric, AlertMetric::CpuUsage);
        assert_eq!(fired[0].value, 95.0);
        assert!(e.evaluate(&rules, &cpu(95.0), at(31)).is_empty());
        assert!(e.evaluate(&rules, &cpu(95.0), at(329)).is_empty());
        assert_eq!(e.evaluate(&rules, &cpu(95.0), at(330)).len(), 1);
    }

    #[test]
    fn disabled_rules_never_fire() {
        let mut rules = rule(AlertMetric::VolumeFull);
        rules[0].enabled = false;
        let mut s = Sample::empty(Instant::now());
        s.volumes.push(Volume { mount_point: "/".into(), total_bytes: 100, available_bytes: 1, ..Default::default() });
        assert!(AlertEvaluator::new().evaluate(&rules, &s, Instant::now()).is_empty());
    }

    #[test]
    fn each_volume_and_gpu_is_its_own_subject() {
        let rules = [AlertRule::default_for(AlertMetric::VolumeFull), AlertRule::default_for(AlertMetric::GpuTemperature)];
        let mut s = Sample::empty(Instant::now());
        for (mount, available) in [("/", 5), ("/home", 50), ("/data", 2)] {
            s.volumes.push(Volume { mount_point: mount.into(), total_bytes: 100, available_bytes: available, ..Default::default() });
        }
        s.gpus.push(Gpu { name: "RTX".into(), temperature_c: Some(90.0), ..Default::default() });
        let t0 = Instant::now();
        let mut e = AlertEvaluator::new();
        let fired = e.evaluate(&rules, &s, t0);
        let subjects: Vec<_> = fired.iter().map(|a| a.subject.as_str()).collect();
        // Volumes fire at once (no Sustain Duration); the GPU needs 10 s.
        assert_eq!(subjects, ["/", "/data"]);
        let fired = e.evaluate(&rules, &s, t0 + Duration::from_secs(10));
        let subjects: Vec<_> = fired.iter().map(|a| a.subject.as_str()).collect();
        assert_eq!(subjects, ["RTX"]);
    }

    #[test]
    fn low_battery_only_while_discharging() {
        let rules = rule(AlertMetric::BatteryLow);
        let battery = |state| Battery { charge_percent: 10.0, state, time_remaining_secs: None, wear_percent: None };
        let mut s = Sample::empty(Instant::now());
        s.battery = Some(battery(BatteryState::Charging));
        let mut e = AlertEvaluator::new();
        assert!(e.evaluate(&rules, &s, Instant::now()).is_empty());
        s.battery = Some(battery(BatteryState::Discharging));
        assert_eq!(e.evaluate(&rules, &s, Instant::now()).len(), 1);
    }

    #[test]
    fn unavailable_metrics_never_fire() {
        let rules = AlertRule::defaults();
        let mut s = Sample::empty(Instant::now());
        s.cpu.usage_percent = 10.0;
        let t0 = Instant::now();
        let mut e = AlertEvaluator::new();
        assert!(e.evaluate(&rules, &s, t0).is_empty());
        assert!(e.evaluate(&rules, &s, t0 + Duration::from_secs(600)).is_empty());
    }
}
