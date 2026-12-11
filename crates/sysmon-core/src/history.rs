//! The History Window: the latest Samples, kept in memory for the charts.

use std::collections::VecDeque;
use std::time::Duration;

use crate::sample::Sample;

/// How far back the History Window reaches.
pub const DEFAULT_WINDOW: Duration = Duration::from_secs(60);

#[derive(Debug, Clone)]
pub struct HistoryWindow {
    window: Duration,
    capacity: usize,
    samples: VecDeque<Sample>,
}

impl HistoryWindow {
    pub fn new(window: Duration, interval: Duration) -> Self {
        let capacity = capacity(window, interval);
        Self { window, capacity, samples: VecDeque::with_capacity(capacity) }
    }

    /// The number of samples the window holds at most.
    pub fn capacity(&self) -> usize {
        self.capacity
    }

    pub fn len(&self) -> usize {
        self.samples.len()
    }

    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }

    /// Keeps the window's duration for a new Sampling Interval, dropping the
    /// oldest samples if it now holds fewer.
    pub fn set_interval(&mut self, interval: Duration) {
        self.capacity = capacity(self.window, interval);
        self.trim();
    }

    /// Adds a sample, without its processes, dropping the oldest if full.
    pub fn push(&mut self, sample: &Sample) {
        self.samples.push_back(sample.without_processes());
        self.trim();
    }

    pub fn latest(&self) -> Option<&Sample> {
        self.samples.back()
    }

    pub fn samples(&self) -> impl ExactSizeIterator<Item = &Sample> {
        self.samples.iter()
    }

    /// One value per sample, oldest first; `None` where it was Unavailable.
    pub fn series(&self, value: impl Fn(&Sample) -> Option<f64>) -> Vec<Option<f64>> {
        self.samples.iter().map(value).collect()
    }

    fn trim(&mut self) {
        while self.samples.len() > self.capacity {
            self.samples.pop_front();
        }
    }
}

fn capacity(window: Duration, interval: Duration) -> usize {
    let interval = interval.as_secs_f64().max(0.001);
    (window.as_secs_f64() / interval).ceil().max(1.0) as usize
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    fn sample_with_cpu(usage: f32) -> Sample {
        let mut s = Sample::empty(Instant::now());
        s.cpu.usage_percent = usage;
        s.processes.push(Default::default());
        s
    }

    #[test]
    fn capacity_follows_interval() {
        let secs = Duration::from_secs;
        assert_eq!(HistoryWindow::new(secs(60), secs(1)).capacity(), 60);
        assert_eq!(HistoryWindow::new(secs(60), Duration::from_millis(500)).capacity(), 120);
        assert_eq!(HistoryWindow::new(secs(60), secs(5)).capacity(), 12);
    }

    #[test]
    fn drops_oldest_when_full_and_keeps_no_processes() {
        let mut h = HistoryWindow::new(Duration::from_secs(3), Duration::from_secs(1));
        for usage in [10.0, 20.0, 30.0, 40.0] {
            h.push(&sample_with_cpu(usage));
        }
        let series = h.series(|s| Some(s.cpu.usage_percent as f64));
        assert_eq!(series, vec![Some(20.0), Some(30.0), Some(40.0)]);
        assert!(h.samples().all(|s| s.processes.is_empty()));
    }

    #[test]
    fn longer_interval_trims_the_window() {
        let mut h = HistoryWindow::new(Duration::from_secs(60), Duration::from_secs(1));
        for i in 0..60 {
            h.push(&sample_with_cpu(i as f32));
        }
        h.set_interval(Duration::from_secs(5));
        assert_eq!(h.len(), 12);
        assert_eq!(h.latest().unwrap().cpu.usage_percent, 59.0);
    }
}
