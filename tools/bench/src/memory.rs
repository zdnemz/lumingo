//! Peak resident memory of this process, sampled from a background thread, and
//! the working set of another process, sampled on demand.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use sysinfo::{Pid, ProcessesToUpdate, System, get_current_pid};

const POLL: Duration = Duration::from_millis(10);

/// The unit every reading here is reported in.
const BYTES_PER_MB: f64 = 1024.0 * 1024.0;

/// How often the soak driver samples the working set of the server it runs.
pub const WORKING_SET_INTERVAL: Duration = Duration::from_secs(5);

/// The minute the baseline is taken from, when a run reaches it.
const MINUTE_TEN: Duration = Duration::from_secs(10 * 60);

/// Starts polling when created and reports the highest value seen when stopped.
pub struct PeakMemorySampler {
    stop: Arc<AtomicBool>,
    peak_bytes: Arc<AtomicU64>,
    thread: Option<JoinHandle<()>>,
}

fn current_rss_bytes(system: &mut System) -> Option<u64> {
    let pid = get_current_pid().ok()?;
    system.refresh_processes(ProcessesToUpdate::Some(&[pid]), true);
    system.process(pid).map(sysinfo::Process::memory)
}

impl PeakMemorySampler {
    pub fn start() -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let peak_bytes = Arc::new(AtomicU64::new(0));
        let thread = {
            let stop = Arc::clone(&stop);
            let peak = Arc::clone(&peak_bytes);
            std::thread::spawn(move || {
                let mut system = System::new();
                while !stop.load(Ordering::Acquire) {
                    if let Some(bytes) = current_rss_bytes(&mut system) {
                        peak.fetch_max(bytes, Ordering::AcqRel);
                    }
                    std::thread::sleep(POLL);
                }
                // One last reading so a short run still reports something.
                if let Some(bytes) = current_rss_bytes(&mut system) {
                    peak.fetch_max(bytes, Ordering::AcqRel);
                }
            })
        };
        Self {
            stop,
            peak_bytes,
            thread: Some(thread),
        }
    }

    /// Stops the sampler and returns the peak in MB, or `None` if the platform
    /// gave no reading at all.
    pub fn stop(mut self) -> Option<f64> {
        self.stop.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
        let bytes = self.peak_bytes.load(Ordering::Acquire);
        (bytes > 0).then(|| bytes as f64 / BYTES_PER_MB)
    }
}

impl Drop for PeakMemorySampler {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
    }
}

/// Reads the resident set of another process — the server the soak driver runs
/// — on demand, and keeps every reading it took.
pub struct WorkingSetSampler {
    pid: Pid,
    system: System,
    started: Instant,
    samples: Vec<f64>,
    elapsed: Vec<Duration>,
}

impl WorkingSetSampler {
    pub fn new(pid: u32) -> Self {
        Self {
            pid: Pid::from_u32(pid),
            system: System::new(),
            started: Instant::now(),
            samples: Vec::new(),
            elapsed: Vec::new(),
        }
    }

    /// Reads the child's resident set right now, in MB. `None` once the child
    /// is gone, so a run that outlives its server still finishes.
    pub fn sample(&mut self) -> Option<f64> {
        self.system
            .refresh_processes(ProcessesToUpdate::Some(&[self.pid]), true);
        let bytes = self.system.process(self.pid)?.memory();
        let megabytes = bytes as f64 / BYTES_PER_MB;
        self.samples.push(megabytes);
        self.elapsed.push(self.started.elapsed());
        Some(megabytes)
    }

    /// Every reading taken so far, oldest first.
    pub fn samples(&self) -> &[f64] {
        &self.samples
    }

    /// The largest reading taken so far, in MB.
    pub fn peak_mb(&self) -> Option<f64> {
        self.samples.iter().copied().reduce(f64::max)
    }

    /// The baseline of the run: the minute-10 reading when the run reached
    /// minute 10, otherwise the first reading of the run.
    pub fn baseline_mb(&self) -> Option<f64> {
        match self.elapsed.iter().position(|at| *at >= MINUTE_TEN) {
            Some(index) => self.samples.get(index).copied(),
            None => self.samples.first().copied(),
        }
    }

    /// The last reading of the run.
    pub fn end_mb(&self) -> Option<f64> {
        self.samples.last().copied()
    }

    /// The growth from the baseline to the end of the run, in percent.
    pub fn growth(&self) -> Option<f64> {
        Some(growth_percent(self.baseline_mb()?, self.end_mb()?))
    }
}

/// The growth from `baseline` to `end`, as a percentage of the baseline.
///
/// A baseline of zero has no meaningful percentage, so it reports `0.0`.
pub fn growth_percent(baseline: f64, end: f64) -> f64 {
    if baseline == 0.0 {
        return 0.0;
    }
    (end - baseline) / baseline * 100.0
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::process::{Child, Command, Stdio};

    /// The megabytes the child process holds, told to it by the parent.
    const CHILD_MEMORY_MB: &str = "LUMINGO_BENCH_CHILD_MEMORY_MB";

    /// How long the child holds its memory when nobody stops it.
    const CHILD_HOLD: Duration = Duration::from_secs(60);

    /// The child half of `a_child_process_working_set_is_read`: it only works
    /// when the parent asks for it through the environment.
    #[test]
    #[ignore = "the parent process runs this one"]
    fn the_child_process_holds_memory() {
        let Ok(megabytes) = std::env::var(CHILD_MEMORY_MB) else {
            return;
        };
        let megabytes: usize = megabytes.parse().expect("megabytes");
        let mut block = vec![0_u8; megabytes * 1024 * 1024];
        // Touch one byte in every page, or the operating system never commits
        // the block and the working set stays small.
        for index in (0..block.len()).step_by(4096) {
            block[index] = 1;
        }
        std::thread::sleep(CHILD_HOLD);
        drop(block);
    }

    /// A child process, killed when the test ends however it ends.
    struct ChildGuard(Child);

    impl ChildGuard {
        /// Starts the child of this test binary. Without `megabytes` the child
        /// does nothing and exits straight away.
        fn spawn(megabytes: Option<usize>) -> Self {
            let exe = std::env::current_exe().expect("the test binary");
            let mut command = Command::new(exe);
            command
                .arg("--ignored")
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            if let Some(megabytes) = megabytes {
                command.env(CHILD_MEMORY_MB, megabytes.to_string());
            }
            Self(command.spawn().expect("the child process"))
        }

        fn id(&self) -> u32 {
            self.0.id()
        }

        fn wait(&mut self) {
            let _ = self.0.wait();
        }
    }

    impl Drop for ChildGuard {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    /// Samples until the working set reaches `wanted`, or gives up.
    fn wait_for(sampler: &mut WorkingSetSampler, wanted: f64) -> Option<f64> {
        let deadline = Instant::now() + Duration::from_secs(20);
        while Instant::now() < deadline {
            if let Some(reading) = sampler.sample() {
                if reading >= wanted {
                    return Some(reading);
                }
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        None
    }

    #[test]
    fn the_peak_rises_when_memory_is_used() {
        let sampler = PeakMemorySampler::start();
        std::thread::sleep(Duration::from_millis(60));
        // 96 MB, touched page by page so the operating system really commits it.
        let mut block = vec![0_u8; 96 * 1024 * 1024];
        for index in (0..block.len()).step_by(4096) {
            block[index] = 1;
        }
        std::thread::sleep(Duration::from_millis(120));
        let held = block
            .iter()
            .step_by(4096)
            .map(|b| u64::from(*b))
            .sum::<u64>();
        let peak = sampler.stop().expect("a reading");
        drop(block);
        assert!(held > 0);
        assert!(
            peak >= 90.0,
            "peak {peak} MB should include the 96 MB block"
        );
    }

    #[test]
    fn stopping_twice_in_a_row_is_not_possible_and_drop_is_safe() {
        let sampler = PeakMemorySampler::start();
        drop(sampler);
    }

    #[test]
    fn a_child_process_working_set_is_read() {
        // The child holds 256 MB, far more than this process ever uses.
        let child = ChildGuard::spawn(Some(256));
        let mut sampler = WorkingSetSampler::new(child.id());
        let reading = wait_for(&mut sampler, 200.0).expect("the child's working set");
        let mut system = System::new();
        let own = current_rss_bytes(&mut system).expect("our own reading") as f64 / BYTES_PER_MB;
        assert!(
            reading > own,
            "the sampler read {reading} MB, but this process only uses {own} MB"
        );
        assert!(sampler.peak_mb().expect("a peak") >= reading);
    }

    #[test]
    fn a_child_that_has_exited_reads_as_nothing() {
        let mut child = ChildGuard::spawn(None);
        child.wait();
        let mut sampler = WorkingSetSampler::new(child.id());
        assert!(
            sampler.sample().is_none(),
            "a child that has exited has no working set"
        );
    }

    #[test]
    fn the_baseline_is_the_minute_ten_reading_when_the_run_reaches_it() {
        let mut sampler = WorkingSetSampler::new(1);
        sampler.samples.extend([10.0, 11.0]);
        sampler
            .elapsed
            .extend([Duration::from_secs(0), Duration::from_secs(5)]);
        // A run that never reaches minute 10 is measured from its first reading.
        assert_eq!(sampler.baseline_mb(), Some(10.0));
        assert_eq!(sampler.end_mb(), Some(11.0));
        assert_eq!(sampler.growth(), Some(growth_percent(10.0, 11.0)));

        sampler.samples.push(20.0);
        sampler.elapsed.push(MINUTE_TEN);
        assert_eq!(sampler.baseline_mb(), Some(20.0));
        assert_eq!(sampler.end_mb(), Some(20.0));
        assert_eq!(sampler.growth(), Some(0.0));
    }

    #[test]
    fn the_growth_is_the_change_over_the_baseline() {
        // No change, no growth.
        assert_eq!(growth_percent(100.0, 100.0), 0.0);
        // A bigger end is a positive growth, a smaller end a negative one.
        assert!((growth_percent(100.0, 150.0) - 50.0).abs() < 1e-9);
        assert!((growth_percent(100.0, 50.0) + 50.0).abs() < 1e-9);
        assert!((growth_percent(200.0, 250.0) - 25.0).abs() < 1e-9);
        // It is a percentage, not a fraction.
        assert!(growth_percent(100.0, 150.0) > 1.0);
        assert_eq!(growth_percent(100.0, 150.0), 50.0);
        // A baseline of zero has no percentage to report.
        assert_eq!(growth_percent(0.0, 10.0), 0.0);
    }
}
