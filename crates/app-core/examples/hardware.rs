//! Prints this process's hardware reading as one line of JSON.
//!
//! The benchmark harness has its own copy of the floor rule and reads the
//! machine on its own. This probe is the app's half made visible, so the two
//! can be compared under the same cap:
//!
//! ```sh
//! taskset -c 0-3 cargo run -q -p app-core --example hardware
//! ```
//!
//! The processor count it prints is the logical processors this process may
//! use, so it follows the cap: 4 under the cap above, the machine's own count
//! without it.

use std::process::ExitCode;

use serde::Serialize;

use app_core::hardware;

/// The three readings a comparison needs, and nothing else.
///
/// Each value is an `Option`, so a reading the operating system did not give
/// is written as `null` rather than as a number this module invented.
#[derive(Serialize)]
struct Reading {
    logical_cores: Option<u32>,
    ram_total_bytes: Option<u64>,
    profile_tag: &'static str,
}

fn main() -> ExitCode {
    let profile = hardware::detect();
    let reading = Reading {
        logical_cores: profile.logical_cores,
        ram_total_bytes: profile.ram_total_bytes,
        profile_tag: hardware::profile_tag(&profile),
    };
    // One line on stdout: the other side of the comparison reads it with a
    // JSON parser, and a pretty-printed object would not be one line.
    match serde_json::to_string(&reading) {
        Ok(line) => {
            println!("{line}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("hardware probe: cannot write the reading: {error}");
            ExitCode::FAILURE
        }
    }
}
