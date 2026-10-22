//! What machine a result came from.
//!
//! The processor count this module records is **the logical processors this
//! process may use**: the standard library's own reading, which honours
//! processor affinity and, on Windows, job limits. A run capped with `taskset`
//! therefore records the parallelism it actually had, and the harness's floor
//! guard sees the same machine the app sees — a result file that names the
//! machine it ran on is only worth something if that machine is the one the
//! run was given.
//!
//! A count the system did not report is `0`, which means "not measured" and
//! never "one processor": a machine that looked like a one-processor machine
//! would sit under the floor's limit of four and be accepted as a floor
//! machine. `0` is refused by the floor guard and by the result validator, so
//! an unreadable count publishes nothing.

use std::num::NonZeroUsize;

use serde::{Deserialize, Serialize};
use sysinfo::System;

/// The logical processors this process may use, or `0` when the system did
/// not report a count.
fn logical_processors_of(reported: Option<NonZeroUsize>) -> u32 {
    // A count the system did not report is 0 — "not measured" — and never 1:
    // a machine that looked like a one-processor machine would sit under the
    // floor's limit of four and be accepted as a floor machine.
    reported
        .and_then(|count| u32::try_from(count.get()).ok())
        .unwrap_or_default()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MachineInfo {
    /// The exact string the operating system reports, never a marketing name.
    pub cpu: String,
    /// The logical processors this process may use. `0` means the system did
    /// not report a count.
    pub logical_processors: u32,
    pub ram_mb: u64,
    pub os: String,
}

impl MachineInfo {
    pub fn detect() -> Self {
        let mut system = System::new();
        system.refresh_cpu_all();
        system.refresh_memory();
        let cpu = system
            .cpus()
            .first()
            .map(|cpu| cpu.brand().trim().to_owned())
            .filter(|brand| !brand.is_empty())
            .unwrap_or_else(|| "unknown".to_owned());
        Self {
            cpu,
            // `available_parallelism` is the standard library's own reading and
            // honours processor affinity and, on Windows, job limits, so a
            // capped process records the parallelism it may use. The machine's
            // own CPU list does not: it names every processor the machine has,
            // however few of them this process was given.
            logical_processors: logical_processors_of(std::thread::available_parallelism().ok()),
            ram_mb: system.total_memory() / (1024 * 1024),
            os: System::long_os_version().unwrap_or_else(|| "unknown".to_owned()),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroUsize;

    use super::{MachineInfo, logical_processors_of};

    #[test]
    fn detection_finds_something_plausible() {
        let machine = MachineInfo::detect();
        assert!(machine.ram_mb > 0);
        assert!(!machine.cpu.is_empty());
        assert!(!machine.os.is_empty());
        // The count is either the system's or nothing: never an invented one.
        match std::thread::available_parallelism() {
            Ok(reported) => assert_eq!(machine.logical_processors as usize, reported.get()),
            Err(_) => assert_eq!(machine.logical_processors, 0),
        }
    }

    #[test]
    fn a_count_the_system_did_not_report_is_not_measured() {
        assert_eq!(logical_processors_of(None), 0);
        assert_eq!(logical_processors_of(NonZeroUsize::new(4)), 4);
    }
}
