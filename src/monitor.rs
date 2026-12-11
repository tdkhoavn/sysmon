//! The live state the UI reads: the latest Sample, the History Window and
//! the settings, fed by a sampler thread; Alerts fire from here.

use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use nsh_core::notifications::Notification;
use nsh_core::prelude::*;
use sysmon_core::alerts::{AlertEvaluator, AlertMetric};
use sysmon_core::history::{DEFAULT_WINDOW, HistoryWindow};
use sysmon_core::sample::Sample;
use sysmon_core::settings::Settings;
use sysmon_core::source::{FakeSource, SampleSource, SystemSource};

use crate::strings;

/// How long after start the first Sample is taken: long enough for a CPU
/// usage reading (`sysinfo::MINIMUM_CPU_UPDATE_INTERVAL` is 200 ms on Linux).
const FIRST_SAMPLE_DELAY: Duration = Duration::from_millis(250);

/// Makes the Sample Source, on the sampler thread (`sysinfo`'s handles do
/// not move between threads).
pub type SourceFactory = Arc<dyn Fn() -> Box<dyn SampleSource> + Send + Sync>;

/// How the app is set up: the machine and the user's settings file, or, in
/// tests, a fake source and no file.
#[derive(Clone)]
pub struct AppConfig {
    pub source: SourceFactory,
    pub settings_path: Option<PathBuf>,
    /// Started at login (`--hidden`): only the tray icon shows.
    pub start_hidden: bool,
}

impl AppConfig {
    pub fn system() -> Self {
        Self {
            source: Arc::new(|| match SystemSource::new() {
                Ok(source) => Box::new(source),
                Err(e) => {
                    log::error!("cannot read this machine: {e}");
                    Box::new(FakeSource::new([]))
                }
            }),
            settings_path: Settings::default_path(),
            start_hidden: std::env::args().any(|a| a == "--hidden"),
        }
    }

    pub fn demo() -> Self {
        Self { source: Arc::new(|| Box::new(FakeSource::demo())), settings_path: None, start_hidden: false }
    }
}

/// The signals every view reads.
#[derive(Clone, Copy)]
pub struct Monitor {
    pub latest: Signal<Option<Rc<Sample>>>,
    pub history: Signal<HistoryWindow>,
    pub settings: Signal<Settings>,
}

impl Monitor {
    pub fn get() -> Self {
        use_context::<Monitor>().expect("Monitor is provided by the app")
    }

    /// Reads the latest Sample (subscribing); `None` before the first one.
    pub fn with_latest<R>(&self, f: impl FnOnce(Option<&Sample>) -> R) -> R {
        self.latest.with(|s| f(s.as_deref()))
    }

    /// Whether `value` of `metric` is past its enabled Alert Rule's
    /// Threshold: such values show in the alert color.
    pub fn breached(&self, metric: AlertMetric, value: f64) -> bool {
        self.settings.with(|s| s.rule(metric).is_some_and(|r| r.enabled && r.is_breached_by(value)))
    }

    /// Changes the settings and saves them.
    pub fn update_settings(&self, f: impl FnOnce(&mut Settings)) {
        self.settings.update(f);
    }
}

/// Starts sampling and provides the [`Monitor`] to everything made after.
pub fn start(config: &AppConfig) -> Monitor {
    let settings = config.settings_path.as_deref().map(Settings::load).unwrap_or_default();
    let interval = settings.sampling_interval();
    let monitor = Monitor {
        latest: signal_with(None, SignalEquals::Never),
        history: signal_with(HistoryWindow::new(DEFAULT_WINDOW, interval), SignalEquals::Never),
        settings: signal(settings),
    };
    provide_context(monitor);

    let interval_ms = Arc::new(AtomicU64::new(interval.as_millis() as u64));
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<Sample>();
    {
        let factory = config.source.clone();
        let interval_ms = interval_ms.clone();
        std::thread::Builder::new()
            .name("sampler".into())
            .spawn(move || {
                let mut source = factory();
                // CPU usage is measured between two readings: the source took
                // the first, so the first Sample needs only a short wait.
                let mut wait = FIRST_SAMPLE_DELAY;
                loop {
                    std::thread::sleep(wait.min(Duration::from_millis(interval_ms.load(Ordering::Relaxed))));
                    wait = Duration::MAX;
                    if tx.send(source.sample()).is_err() {
                        break; // The app is gone.
                    }
                }
            })
            .expect("sampler thread");
    }

    // Settings: follow the Sampling Interval, save every change.
    let path = config.settings_path.clone();
    let first = stored(true);
    effect(move || {
        let settings = monitor.settings.get();
        interval_ms.store(settings.sampling_interval_ms, Ordering::Relaxed);
        untracked(|| monitor.history.update(|h| h.set_interval(settings.sampling_interval())));
        if first.replace(false) {
            return;
        }
        if let Some(path) = &path
            && let Err(e) = settings.save(path)
        {
            log::error!("cannot save settings to {}: {e}", path.display());
        }
    });

    let evaluator = stored(AlertEvaluator::new());
    spawn(async move {
        while let Some(sample) = rx.recv().await {
            let alerts = monitor
                .settings
                .with_untracked(|s| evaluator.with(|e| e.evaluate(&s.alert_rules, &sample, Instant::now())));
            batch(|| {
                monitor.history.update(|h| h.push(&sample));
                monitor.latest.set(Some(Rc::new(sample)));
            });
            for alert in alerts {
                let (title, body) = strings::alert(&alert);
                let id = format!("{:?}:{}", alert.metric, alert.subject);
                let shown = show_notification(Notification::new(id, title, body));
                spawn(async move {
                    if !shown.await {
                        log::warn!("no notification service took the alert");
                    }
                });
            }
        }
    });
    monitor
}
