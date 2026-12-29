# Limitations

This is the list of what nobody has measured yet, written so a reader can
decide what to trust. It is not an apology and it is not a plan with dates in
it. Where a number appears below, it is either a target the project set for
itself or a count of files in the tree — never a measurement of how the
program performs.

Read [INSTALL.md](INSTALL.md) for what the build needs, [MODELS.md](MODELS.md)
for what it ships and does not ship, and [PRIVACY.md](PRIVACY.md) for what
leaves the machine. The owner's release steps are in
[OWNER_RELEASE.md](OWNER_RELEASE.md); the notes that travel with a build are
in [RELEASE_NOTES.md](RELEASE_NOTES.md).

## What is not measured

- **The engine choices are unmeasured.** The speech-to-text (STT),
  text-to-speech (TTS) and voice-activity-detection (VAD) candidates have been
  run once, as one sentence that the program said and then wrote down
  (`crates/speech/tests/real_models.rs`). That shows they work together, not how
  good they are. The phoneme model and the ONNX Runtime path have never run
  against a model file. Which engines the program ships
  with is still an open decision, not a settled one.
- **The end-to-end latency target is unmeasured.** PRD NFR-P1 asks for a p95 of
  at or under `3000 ms` from the last speech sample to the first tutor audio
  sample. No run has measured it. **No latency figure is claimed anywhere in
  this document.** The `3000 ms` is a target written down in advance; nothing
  here says the program reaches it.
- **Gate G1 is not met.** That gate asks for chosen STT, TTS and VAD settings
  and a phoneme model, each with result files, for the `3000 ms` target to be
  confirmed as reachable or revised in a decision record, and for the owner's
  decision on one open question. None of those conditions is satisfied.
  **No gate in the roadmap has been approved**, and every gate's date field
  is still empty.
- **The benchmark recordings the plan called for were skipped.** The
  benchmark plan's fixture sets F2, F3, F5 and F6 are recordings the owner has
  to make: read scripts, room noise, deliberate sound substitutions. The
  repository holds the generated sweep set F1 and the generated end-to-end
  fixture — the tone `benchmarks/fixtures/e2e/tone-2s.wav` and the script
  `benchmarks/fixtures/e2e/script.txt` — but none of the owner's own
  recordings. The suites that need the owner's voice — the STT, TTS, VAD and
  phoneme suites — therefore never ran, and `benchmarks/results/` holds no
  engine-suite result file. The outcome is not a bad number. It is no number.

## The engines

The speech engines sit behind Cargo features that are **off by default**:

- `sherpa` in `crates/speech` — the real VAD, STT and TTS adapters.
- `cpal-backend` in `crates/audio-io` — the real microphone and speaker
  backend.
- `ort-backend` in `crates/pron-engine` — the ONNX Runtime adapter that reads
  a WAV file for phoneme scoring.

The desktop app turns the first two on with its own `voice` feature. The release
build has it on. A plain `cargo build` has **no speech engine** and **no
microphone**: the listening tasks are left out of a lesson and a conversation is
typed. The screens for the models, the microphone test, the spoken conversation
and the listening tasks have been tried with pretend sound only, never with a
microphone or a speaker. Tasks that judge how the learner speaks are left out in
every build.

The models are in neither the repository nor the release. Three entries of
`models/manifest.toml` can be downloaded, one for each part of the voice. The
others carry `version = "candidate"` and an empty `files` list, and the model
manager refuses such an entry before it makes any network request. The hosts
the manifest names are `github.com` and `huggingface.co`. If a file changes or
disappears there, the download fails until a new version of Lumingo names
another one. The download path checks the URL and not the
host, so a redirect could reach another HTTPS host. In the release build the
program looks for `models/manifest.toml` next to the executable, where the zip
puts it.

## The release build

A release is three zips, for Windows x64, macOS (both chips) and Linux x64, with a
`checksums.txt` next to them. The program opens in its own window.

- **The zips are hardly tried.** `.github/workflows/release.yml` builds the three
  zips and opens each on GitHub's machines for 25 seconds, but nothing is clicked
  there. The Windows app was used on Windows 11 from a build made on Linux. The
  Linux zip was opened on Ubuntu, under a virtual X11 display with a software
  renderer. **Nobody has used the macOS app or seen its window.** Wayland and a
  screen reader are untested.
- **Three things the old web interface had are not in the app.** They are the
  screen that shows the last requests to the AI, the diagnostics screen and
  the recordings switch. The engine still has all three.
- **The course is not finished.** The zips hold the units that are written so far,
  out of 180 that are planned. A second model checked them; the owner has not
  reviewed them.
- **The program is unsigned.** Windows and macOS warn on the first start, because
  they cannot check who published it. [INSTALL.md](INSTALL.md) says how to open it,
  and `checksums.txt` lets the reader check the zip.
- **The release build listens and speaks only after its models are downloaded.**
  The speaking steps in the owner's release walk are recorded as untested, never as
  passed.

## The estimates

Level estimates are computed on the learner's own machine, from their own
recorded work, and are always labelled as estimates. Each one carries a
confidence figure and an evidence drill-down: the attempts behind it, with
the response, the quotes and the scorer's reason, so the number can be
checked rather than believed.

- A free-mode session never counts toward an estimate.
- A generated item never counts toward an estimate.

Pronunciation feedback is experimental, and every screen that shows it says
so. The rule-based grammar checker that backs part of that feedback has a
gap that was measured, not assumed: it does not catch subject-verb
agreement, which is the most common error of the target learners, so what it
reports is a weak alarm rather than a verdict. The measurements and the
sentences they were taken on are in `docs/GRAMMAR_CHECK.md`.

## The soak

One soak run has been made. It drove the local server that the project had
before the desktop app replaced it. The `soak` command now starts the learning
engine on its own (`crates/app-core/examples/session_host.rs`), and no
acceptance run has been made with it. The run held a scripted text-chat session
against a local stub provider, read the working set of the server process every
five seconds,
and wrote one result file under `benchmarks/results/`. The numbers it
measured are in that file. What follows is what the run covered and what it
did not, because a limit that is not written down reads as a result.

- **The session was text-only.** The build carries no speech engine and no
  microphone — the `sherpa` and `cpal-backend` features are off by default —
  and the machine has no audio device. The voice path's share of the working
  set is therefore unmeasured. The speaking steps cannot be run from this
  build at all, so the soak did not come near them.
- **The provider was a local stub on loopback, not the owner's provider.**
  The run talked to a minimal OpenAI-compatible stub bound to `127.0.0.1`,
  with a throwaway key that is a constant in the source. No key was spent, no
  traffic left the machine, and no real model took part. The turn traffic is
  not a measurement of how a provider behaves under load.
- **The run was on a Linux development machine, so it says nothing about the
  8 GB floor.** The result file's profile tag is `dev`, and the harness
  refuses to tag a run `floor` unless the machine really is capped to it.
  PRD NFR-P6's ceiling of `1.2 GB` for the peak working set on FLOOR is a
  different number from PRD NFR-R2's growth clause, and this run is evidence
  for neither. This run makes no claim about an 8 GB machine.
- **The window's own memory was not measured.** The run measured the engine's
  process. The desktop app holds the engine and the window in one process, and
  nobody has measured that process.
- **It was one run, on one day, on one machine.** A single run shows one
  session. It is not a survey, and it says nothing about another day, another
  machine, another workload or another session length.
- **The measurement is the server's resident working set.** The driver's own
  memory is not the measurement.

## What would close the gap

Each gap below has an owner and a thing that would close it. No dates: the
order is the owner's to set.

| Gap | Owner | What closes it |
|---|---|---|
| No engine has been measured | The owner | The benchmark suites run on the owner's machine, with the F2, F3, F5 and F6 recordings made and result files written |
| The `3000 ms` target is unmeasured | The owner | The same run on the 8 GB profile — `sh scripts/e2e-run.sh --profile floor`, on a machine that is really capped to it — producing the end-to-end result files |
| Gate G1 is not met, and no gate is approved | The owner | The owner's approval, with the date written next to the gate |
| The pipeline is unproven | The owner | A green run of the release workflow, and somebody who opens each zip on a real computer |
| The course is not finished, and no unit is reviewed | The owner | The rest of the units, and the owner's review |
| No phoneme model, so nothing scores pronunciation | The owner | A `pron` entry of the manifest with a file path, a SHA-256, a size and a licence read at the source |
| No microphone and no speaker has been used | The owner | A device day on a real 8 GB machine with the audio features enabled, and the network capture taken during a full session |
| The program is unsigned | The owner | A signing step in the pipeline, and the decision of whether a release should carry one at all |
| The memory of the whole app is unmeasured | The owner | The owner reads the app's memory from the Windows task manager during a session, and notes it in the report |
