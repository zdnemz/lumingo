//! The app's reading and its tag agree — on any machine, and quickly.
//!
//! No number a machine must have is written down here: the counts this file
//! asserts are the ones the process itself reports, so it passes on a
//! 4-core CI machine and on a 16-core workstation alike. What is pinned is
//! the rule, not the machine.
//!
//! The meaning of the count is the one the whole slice settles: the logical
//! processors this process may use. The reading and the standard library's
//! own are therefore the same number, and the tag follows the floor rule
//! applied to the readings the process actually made.

use app_core::hardware::{self, FLOOR_MAX_LOGICAL_CORES, FLOOR_MAX_RAM_BYTES};

#[test]
fn the_count_detect_reports_is_the_parallelism_this_process_may_use() {
    let profile = hardware::detect();
    match std::thread::available_parallelism() {
        Ok(parallelism) => {
            let expected = u32::try_from(parallelism.get()).ok();
            assert_eq!(profile.logical_cores, expected);
            assert!(profile.logical_cores.is_some_and(|cores| cores >= 1));
        }
        Err(_) => {
            // The system did not report the count, and the app does not invent
            // one in its place.
            assert_eq!(profile.logical_cores, None);
        }
    }
}

#[test]
fn the_tag_of_this_machines_readings_is_the_floor_rule_applied_to_those_readings() {
    let profile = hardware::detect();
    let expected = match (profile.ram_total_bytes, profile.logical_cores) {
        (Some(ram), Some(cores))
            if ram <= FLOOR_MAX_RAM_BYTES && cores <= FLOOR_MAX_LOGICAL_CORES =>
        {
            "floor"
        }
        // An unmeasured value is not "at most" anything, so it is `dev`.
        _ => "dev",
    };
    assert_eq!(hardware::profile_tag(&profile), expected);
}

#[test]
fn the_profile_assess_builds_from_the_measured_readings_carries_the_same_tag() {
    let detected = hardware::detect();
    let assessed = hardware::assess(detected.ram_total_bytes, detected.logical_cores);
    assert_eq!(assessed.logical_cores, detected.logical_cores);
    assert_eq!(assessed.ram_total_bytes, detected.ram_total_bytes);
    assert_eq!(
        hardware::profile_tag(&assessed),
        hardware::profile_tag(&detected)
    );
}

#[test]
fn the_tag_follows_the_floor_rule_for_readings_it_knows() {
    let at_the_caps = hardware::assess(Some(FLOOR_MAX_RAM_BYTES), Some(FLOOR_MAX_LOGICAL_CORES));
    assert_eq!(hardware::profile_tag(&at_the_caps), "floor");

    // One processor over the cap: the reading is no longer the floor's.
    let one_processor_over =
        hardware::assess(Some(FLOOR_MAX_RAM_BYTES), Some(FLOOR_MAX_LOGICAL_CORES + 1));
    assert_eq!(hardware::profile_tag(&one_processor_over), "dev");

    // One MiB of memory over the cap: the same.
    let one_mib_over = hardware::assess(
        Some(FLOOR_MAX_RAM_BYTES + 1024 * 1024),
        Some(FLOOR_MAX_LOGICAL_CORES),
    );
    assert_eq!(hardware::profile_tag(&one_mib_over), "dev");

    // A machine well above the floor is `dev` however it is read.
    let well_above = hardware::assess(Some(24_000_000_000), Some(16));
    assert_eq!(hardware::profile_tag(&well_above), "dev");
}

#[test]
fn an_unmeasured_reading_is_never_the_floor() {
    assert_eq!(
        hardware::profile_tag(&hardware::assess(None, Some(FLOOR_MAX_LOGICAL_CORES))),
        "dev"
    );
    assert_eq!(
        hardware::profile_tag(&hardware::assess(Some(FLOOR_MAX_RAM_BYTES), None)),
        "dev"
    );
    assert_eq!(hardware::profile_tag(&hardware::assess(None, None)), "dev");
}
