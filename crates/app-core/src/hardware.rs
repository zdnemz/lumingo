//! Hardware profile detection.
//!
//! Only what the operating system reports is stored: installed memory and the
//! number of logical processors this process may use. The floor is the minimum
//! hardware of the product requirements (8 GB, 4 logical processors). Nothing
//! here estimates speed; speed is measured by the benchmark harness.
//!
//! ## What the processor count means
//!
//! The count is **the logical processors this process may use**: the
//! parallelism this process actually has, not the CPUs the machine is built
//! with. It is read with [`std::thread::available_parallelism`], the standard
//! library's own reading, which honours processor affinity and, on Windows,
//! job limits — so a process capped to simulate the floor profile reads the
//! capped number. `sysinfo`'s CPU list is not read for this: it reports the
//! processors the machine has and ignores the cap.
//!
//! The standard library owns this definition and the benchmark harness reads
//! the same call (`tools/bench/src/machine.rs`), so the app's copy of the
//! floor rule and the harness's copy mean the same thing.
//!
//! Two floors live here and they are not the same: the product minimum above
//! says whether the machine is good enough to run the tutor, and the floor
//! profile's caps say whether the machine is capped to the hardware the floor
//! measurements were taken on.

use crate::api::HardwareProfile;

/// 8 GB. Written as a decimal figure on purpose: an "8 GB" machine reports a
/// little less than 8 GiB of usable memory, and counting in GiB would reject it.
pub const MINIMUM_RAM_BYTES: u64 = 8_000_000_000;

/// The product floor for logical processors.
pub const MINIMUM_LOGICAL_CORES: u32 = 4;

/// The largest memory a machine may report and still count as the floor profile:
/// 8704 MiB, which leaves room for what the operating system reserves.
///
/// This is the benchmark harness's rule (`tools/bench/src/profile.rs`), not the
/// product's minimum above: the two answer different questions. The product
/// minimum asks "is this machine good enough to run the tutor"; the floor rule
/// asks "is this machine capped to the hardware the floor profile was
/// measured on". The harness tags its results with it, so the app has to carry
/// the same numbers or a row recorded here could be tagged differently from
/// the run it came from.
pub const FLOOR_MAX_RAM_BYTES: u64 = 9_126_805_504;

/// The most logical processors a machine may report and still count as the
/// floor profile. The harness's rule, as above.
pub const FLOOR_MAX_LOGICAL_CORES: u32 = 4;

/// Builds the profile from measured values. Separate from [`detect`] so the
/// floor comparison can be tested without a machine.
pub fn assess(ram_total_bytes: Option<u64>, logical_cores: Option<u32>) -> HardwareProfile {
    let meets_minimum = match (ram_total_bytes, logical_cores) {
        (Some(ram), Some(cores)) => {
            Some(ram >= MINIMUM_RAM_BYTES && cores >= MINIMUM_LOGICAL_CORES)
        }
        _ => None,
    };
    HardwareProfile {
        ram_total_bytes,
        logical_cores,
        minimum_ram_bytes: MINIMUM_RAM_BYTES,
        minimum_logical_cores: MINIMUM_LOGICAL_CORES,
        meets_minimum,
    }
}

/// Measures this machine. It reads operating-system counters and may touch the
/// disk, so callers on the async runtime use `tokio::task::spawn_blocking`.
///
/// The processor count it reports is the logical processors this process may
/// use; the module's documentation says what that means and why the count is
/// read the way it is.
pub fn detect() -> HardwareProfile {
    let mut system = sysinfo::System::new();
    system.refresh_memory();
    // sysinfo reports 0 when the platform call failed.
    let ram = Some(system.total_memory()).filter(|bytes| *bytes > 0);
    // `available_parallelism` honours processor affinity and, on Windows, job
    // limits, which is the number that matters for a process that is capped
    // to simulate the floor profile.
    let cores = std::thread::available_parallelism()
        .ok()
        .and_then(|n| u32::try_from(n.get()).ok());
    assess(ram, cores)
}

/// The profile tag a measurement on this machine carries: `floor` or `dev`.
///
/// The tag follows the benchmark harness's floor rule: `floor` only when the
/// machine reports at most [`FLOOR_MAX_RAM_BYTES`] of memory **and** at most
/// [`FLOOR_MAX_LOGICAL_CORES`] logical processors; otherwise `dev`. A value the
/// operating system did not report is not "at most" anything, so an unmeasured
/// machine is tagged `dev` — the harness refuses a `floor` tag it cannot verify.
pub fn profile_tag(profile: &HardwareProfile) -> &'static str {
    let within_memory = profile
        .ram_total_bytes
        .is_some_and(|ram| ram <= FLOOR_MAX_RAM_BYTES);
    let within_cores = profile
        .logical_cores
        .is_some_and(|cores| cores <= FLOOR_MAX_LOGICAL_CORES);
    if within_memory && within_cores {
        "floor"
    } else {
        "dev"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_floor_is_compared_on_both_values() {
        // (ram, cores, expected)
        let table = [
            (
                Some(MINIMUM_RAM_BYTES),
                Some(MINIMUM_LOGICAL_CORES),
                Some(true),
            ),
            (
                Some(MINIMUM_RAM_BYTES - 1),
                Some(MINIMUM_LOGICAL_CORES),
                Some(false),
            ),
            (
                Some(MINIMUM_RAM_BYTES),
                Some(MINIMUM_LOGICAL_CORES - 1),
                Some(false),
            ),
            (Some(24_000_000_000), Some(12), Some(true)),
            (None, Some(12), None),
            (Some(24_000_000_000), None, None),
            (None, None, None),
        ];
        for (ram, cores, expected) in table {
            assert_eq!(
                assess(ram, cores).meets_minimum,
                expected,
                "{ram:?} {cores:?}"
            );
        }
    }

    #[test]
    fn the_floor_is_eight_decimal_gigabytes_so_a_machine_just_under_eight_gibibytes_passes() {
        let eight_gibibytes = 8 * 1024 * 1024 * 1024;
        assert!(MINIMUM_RAM_BYTES < eight_gibibytes);
        let just_under = eight_gibibytes - 1;
        assert_eq!(assess(Some(just_under), Some(4)).meets_minimum, Some(true));
    }

    #[test]
    fn detect_reports_what_this_machine_has() {
        let profile = detect();
        assert!(profile.logical_cores.is_some_and(|n| n >= 1));
        assert!(profile.ram_total_bytes.is_some_and(|bytes| bytes > 0));
        assert_eq!(profile.minimum_ram_bytes, MINIMUM_RAM_BYTES);
    }

    /// The harness's floor rule, as `tools/bench/src/profile.rs` states it. The
    /// app cannot import it — the bench crate does not depend on `app-core` —
    /// so the numbers are pinned here and the repository's gate
    /// (`scripts/check-bench-contract.mjs`) compares the two sources of truth
    /// by name.
    const HARNESS_FLOOR_MAX_RAM_MB: u64 = 8704;
    const HARNESS_FLOOR_MAX_LOGICAL_PROCESSORS: u32 = 4;

    fn tag_of(ram_bytes: Option<u64>, logical_cores: Option<u32>) -> &'static str {
        profile_tag(&assess(ram_bytes, logical_cores))
    }

    #[test]
    fn the_floor_constants_are_the_harness_numbers() {
        assert_eq!(FLOOR_MAX_RAM_BYTES, 9_126_805_504);
        assert_eq!(FLOOR_MAX_RAM_BYTES, HARNESS_FLOOR_MAX_RAM_MB * 1024 * 1024);
        assert_eq!(
            FLOOR_MAX_LOGICAL_CORES,
            HARNESS_FLOOR_MAX_LOGICAL_PROCESSORS
        );
        assert_eq!(FLOOR_MAX_LOGICAL_CORES, 4);
    }

    #[test]
    fn the_floor_profile_is_not_the_product_minimum() {
        // The two rules answer different questions, so they can disagree: a
        // machine with 9 GiB of memory is good enough for the product but is
        // not capped to the floor profile.
        let nine_gibibytes = 9 * 1024 * 1024 * 1024;
        let product_ok = assess(Some(nine_gibibytes), Some(FLOOR_MAX_LOGICAL_CORES));
        assert_eq!(product_ok.meets_minimum, Some(true));
        assert_eq!(profile_tag(&product_ok), "dev");
        // The memory numbers are not the same number written twice.
        assert_ne!(FLOOR_MAX_RAM_BYTES, MINIMUM_RAM_BYTES);
        // The core counts happen to agree, but they come from different rules
        // and neither constant is the other.
        assert_eq!(MINIMUM_LOGICAL_CORES, FLOOR_MAX_LOGICAL_CORES);
    }

    #[test]
    fn a_machine_at_the_floor_is_floor() {
        assert_eq!(
            tag_of(Some(FLOOR_MAX_RAM_BYTES), Some(FLOOR_MAX_LOGICAL_CORES)),
            "floor"
        );
        // One MiB more memory, one more processor: either one is above the cap.
        assert_eq!(
            tag_of(
                Some(FLOOR_MAX_RAM_BYTES + 1024 * 1024),
                Some(FLOOR_MAX_LOGICAL_CORES)
            ),
            "dev"
        );
        assert_eq!(
            tag_of(Some(FLOOR_MAX_RAM_BYTES), Some(FLOOR_MAX_LOGICAL_CORES + 1)),
            "dev"
        );
    }

    #[test]
    fn a_machine_above_the_floor_is_dev() {
        // 8705 MiB is one MiB over the cap.
        let one_mib = 1024 * 1024;
        assert_eq!(
            tag_of(Some(8705 * one_mib), Some(FLOOR_MAX_LOGICAL_CORES)),
            "dev"
        );
        assert_eq!(
            tag_of(Some(FLOOR_MAX_RAM_BYTES + 1), Some(FLOOR_MAX_LOGICAL_CORES)),
            "dev"
        );
        assert_eq!(tag_of(Some(24_000_000_000), Some(12)), "dev");
    }

    #[test]
    fn an_unmeasured_machine_is_dev() {
        assert_eq!(tag_of(None, Some(FLOOR_MAX_LOGICAL_CORES)), "dev");
        assert_eq!(tag_of(Some(FLOOR_MAX_RAM_BYTES), None), "dev");
        assert_eq!(tag_of(None, None), "dev");
    }
}
