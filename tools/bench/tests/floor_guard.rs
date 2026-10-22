//! The floor guard refuses a tag it cannot verify, and hands out the tag on a
//! machine that is actually capped.
//!
//! The machines here are built, not detected, so the result is the same on
//! every machine the test runs on.

use std::process::Command;

use bench::machine::MachineInfo;
use bench::profile::{GuardError, Profile, check_profile};

/// A machine as the harness records it in a result file.
fn machine(logical_processors: u32, ram_mb: u64) -> MachineInfo {
    MachineInfo {
        cpu: "test cpu".into(),
        logical_processors,
        ram_mb,
        os: "test os".into(),
    }
}

/// The processor count the harness reported in its JSON block.
fn reported_count(stdout: &str) -> Option<u32> {
    stdout
        .lines()
        .find_map(|line| line.trim().strip_prefix("\"logical_processors\": "))
        .and_then(|value| value.trim_end_matches(',').trim().parse().ok())
}

#[test]
fn a_count_the_system_did_not_report_is_refused() {
    // A count of zero is a machine the system did not answer for, not a
    // machine without processors, so the memory half does not matter.
    let uncounted = machine(0, 8704);
    let error = check_profile(Profile::Floor, &uncounted).expect_err("a count of zero is refused");
    assert!(matches!(error, GuardError::CountNotReported), "{error}");
    let text = error.to_string();
    assert!(text.contains("did not report"), "{text}");
    assert!(
        text.contains("the logical processors this run may use"),
        "{text}"
    );
}

#[test]
fn the_capped_machine_is_accepted() {
    // 4 processors and 8704 MB: the numbers the floor rule names, and the case
    // the owner hits on a capped machine.
    let capped = machine(4, 8704);
    assert!(check_profile(Profile::Floor, &capped).is_ok());
}

#[test]
fn the_dev_tag_is_always_allowed() {
    // The `dev` tag claims no cap, so the missing count is not its business.
    assert!(check_profile(Profile::Dev, &machine(0, 0)).is_ok());
}

#[test]
fn the_verdict_line_names_the_count_it_used() {
    let output = Command::new(env!("CARGO_BIN_EXE_bench"))
        .arg("machine")
        .output()
        .expect("the harness runs");
    assert!(output.status.success(), "the machine command failed");
    let stdout = String::from_utf8(output.stdout).expect("utf-8");
    let verdict = stdout.lines().last().expect("a verdict line");
    assert!(
        verdict.contains("the logical processors this run may use"),
        "{verdict}"
    );
    let count = reported_count(&stdout).expect("the JSON block reports a count");
    assert!(verdict.contains(&count.to_string()), "{verdict}");
}
