//! Where Samples come from: the machine ([`SystemSource`]) or, in tests, a
//! script ([`FakeSource`]).

mod fake;
#[cfg(target_os = "linux")]
mod linux;
mod system;
#[cfg(target_os = "windows")]
mod windows;

pub use fake::{FakeSource, demo_sample};
pub use system::{KillError, SystemSource, kill_process};

use crate::sample::Sample;

/// Takes Samples. Rates (bytes per second) are measured since the previous
/// call, so call it once per Sampling Interval.
///
/// Not `Send`: `sysinfo`'s GPU handles are not. A sampler thread creates its
/// source itself, from a `Send` factory.
pub trait SampleSource {
    fn sample(&mut self) -> Sample;
}
