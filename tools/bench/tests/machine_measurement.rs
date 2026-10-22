//! The harness must measure the logical processors this process may use.
//!
//! The test reads the count the harness records and compares it with the
//! count the standard library reports in the same process. Both numbers come
//! from the same reading, so the comparison holds on every machine — a
//! two-processor CI runner and a sixteen-processor workstation alike — and
//! the two disagree exactly when the process is capped, which is the case
//! this slice is about: a harness that read the machine's CPU list would
//! report the whole machine for a run that had a quarter of it.
//!
//! The test cannot cap its own process: setting processor affinity needs a
//! platform call the standard library does not expose, and the crate may not
//! add a dependency or use `unsafe` for it. The capped reading is proved by
//! running the harness under `taskset` instead.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::collections::BTreeMap;

use bench::machine::MachineInfo;
use bench::profile::Profile;
use bench::result::{BenchResult, EngineRecord, Metric, RunState};

#[test]
fn the_recorded_count_is_the_parallelism_this_process_may_use() {
    let machine = MachineInfo::detect();
    let recorded = machine.logical_processors as usize;
    let reported = std::thread::available_parallelism().expect("the system reports a count");
    assert_eq!(
        recorded,
        reported.get(),
        "the harness must record the logical processors this process may use"
    );
    // A process may never have more parallelism than the machine has CPUs.
    let mut system = sysinfo::System::new();
    system.refresh_cpu_all();
    assert!(recorded <= system.cpus().len());
}

#[test]
fn the_recorded_count_is_the_machines_cpu_list_only_when_the_process_may_use_all_of_it() {
    let machine = MachineInfo::detect();
    let recorded = machine.logical_processors as usize;
    let mut system = sysinfo::System::new();
    system.refresh_cpu_all();
    let cpus = system.cpus().len();
    if recorded < cpus {
        // The process may use fewer processors than the machine has, and the
        // harness must record the smaller number, not the machine's list.
        let reported = std::thread::available_parallelism().expect("the system reports a count");
        assert_eq!(recorded, reported.get());
    }
}

/// A result file whose count was never measured is not published: the counts
/// in a result file must be positive, so `0` is refused before it can be
/// written.
#[test]
fn an_unmeasured_count_is_never_published() {
    let result = result_with(0);
    let error = result.validate().expect_err("a count of zero is refused");
    assert!(error.to_string().contains("positive"), "{error}");
}

fn result_with(logical_processors: u32) -> BenchResult {
    BenchResult {
        suite: "stt".into(),
        run_id: "2026-10-20T09-15-00Z".into(),
        profile: Profile::Dev,
        machine: MachineInfo {
            cpu: "Test CPU".into(),
            logical_processors,
            ram_mb: 24_576,
            os: "Test OS".into(),
        },
        engine: EngineRecord {
            id: "stt-test".into(),
            version: "1.0".into(),
            model_sha256: None,
            quantization: None,
            threads: 1,
        },
        state: RunState::Warm,
        fixture_set: "F2@1".into(),
        samples: 1,
        metrics: BTreeMap::from([("wer".to_owned(), Metric::Number(0.1))]),
    }
}
