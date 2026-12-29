# Benchmark report

Two runs have been made. Every measured number in this report was read out of
the result file named in the section it belongs to, and no measured number is
an estimate or a projection. The thresholds quoted in the prose and in the
closing table's "What it says" column are the PRD's own targets, not
measurements.

| suite | section | result file it rests on |
|---|---|---|
| soak | [The soak](#the-soak) | `benchmarks/results/soak-dev-warm-2026-10-21T07-07-51Z.json` |
| e2e | [The end-to-end run](#the-end-to-end-run) | `benchmarks/results/e2e-dev-warm-2026-10-21T13-36-44Z.json` |

The closing table lists every PRD target next to what was measured for it here.
Both runs drove `tutor-server`, the local server the project had until the
desktop app replaced it. The harness now drives the learning engine on its own
(`crates/app-core/examples/session_host.rs`); no run of record has been made
that way.

One target is met, none is revised, and the rest are open: these two runs did
not measure them. The gaps are also listed in
[LIMITATIONS.md](LIMITATIONS.md).

## The soak

The soak ran on 2026-10-21, run id `2026-10-21T07-07-51Z`, on the `dev`
profile. It answers one question: does the server's working set stay flat over
a long session, which is PRD NFR-R2. It answers nothing about speech, latency
or an 8 GB machine; those gaps are listed at the end of this section and in the
closing table.

### What was measured, and how

The `soak` command in `tools/bench` started the real `tutor-server` release
binary as a child process, gave it its own `.env` and its own data folder under
the work directory, and waited for it to print the address it bound. It then
held a text-chat session open against that server over HTTP on loopback,
sending the scripted turns of the `soak-turns@1` fixture at a pace of ten
seconds between turns. The provider behind the server was a minimal
[OI]-compatible stub bound to `127.0.0.1`, so the run made no outbound
connection, no API key was spent, and no real model took part. The driver read
the working set of the server process every five seconds; the numbers below
come from those readings and from the driver's own turn bookkeeping.

The run itself:

| field | value |
|---|---|
| `suite` | `soak` |
| `profile` | `dev` |
| `state` | `warm` |
| `fixture_set` | `soak-turns@1` |
| `run_id` | `2026-10-21T07-07-51Z` |
| `session_minutes` | `120.02650251823334` |
| `turns_completed` | `707` |
| `turn_failures` | `0` |
| `samples` | `1440` |

The machine, as the result file records it: an AMD Ryzen 7 4800H with Radeon
Graphics, 16 logical processors, **7941 MB of RAM**, Linux (Ubuntu 24.04). The
engine, as the result file records it: `tutor-server` version `0.0.0`, 16
threads, `model_sha256` null and `quantization` null — the build carries no
model.

The session was text-only. The build has no speech engine and no microphone,
so the voice path contributed nothing to the working set and is not measured
by this run.

### The checkpoints

The growth rule the run uses is fixed in advance: the baseline is the reading
at minute 10, the end is the last reading of the run, and

```
growth % = (end − baseline) / baseline × 100
```

| checkpoint | working set (MB) |
|---|---|
| minute 10 — the baseline (`rss_at_minute_10_mb`, `rss_baseline_mb`) | `165.73828125` |
| minute 30 (`rss_at_minute_30_mb`) | `166.0546875` |
| minute 120 (`rss_at_minute_120_mb`) | `169.2421875` |
| last reading (`rss_at_end_mb`) | `169.734375` |
| peak (`rss_peak_mb`) | `169.734375` |

Between minute 10 and the end of the run the working set moved by
`3.99609375 MB` on a baseline of `165.73828125 MB`.

### The verdict

**NFR-R2 is met.** The measured growth is
`working_set_growth_percent = 2.411086756699427`, that is **2.41 %** against
the target of under 10 percent. The growth was below the threshold that would
have triggered a leak hunt, so none was run; this is not a clean bill of health
for a different workload, it is the absence of a trigger on this one.

NFR-R2's growth clause is the only claim this run makes. NFR-P6's ceiling of
`1.2 GB` for the peak working set on the FLOOR profile is a different number,
measured on a different profile, and this run is evidence for neither the
ceiling nor the floor.

### The sample distribution

All `1440` readings of `rss_samples_mb`:

| statistic | working set (MB) |
|---|---|
| count | `1440` |
| min | `161.359375` |
| p50 | `166.65234375` |
| p95 | `166.7265625` |
| p99 | `166.74609375` |
| max | `169.734375` |

The minimum is below the baseline: the server's working set fell as well as
rose during the session. The spread between p50 and max is `3.08203125 MB`.

### How to repeat it

The acceptance command, run from the repository root:

```
cargo run -p bench --release -- soak --minutes 120
```

The wrapper that builds the server first, keeps the log, and writes the result
into `benchmarks/results/`:

```
sh scripts/soak-run.sh [--minutes N] [--profile TAG] [--dry-run]
```

`--minutes N` shortens the run; `--dry-run` prints the commands and runs
nothing. `--profile TAG` says which profile the result is tagged with: `dev` by
default, and `floor` for a run on a machine that is really capped to the floor
profile. The harness refuses a `floor` tag on any other machine, so the caller
chooses the tag and the harness decides whether it is allowed. The work
directory defaults to `/var/tmp/lumingo-soak/<run_id>` (the OS temporary
directory on Windows), and it holds the server's `.env`, its data folder and
`soak.log`. Each run writes its own result file: a `dev` run writes
`benchmarks/results/soak-dev-warm-<run_id>.json` and a `floor` run writes
`benchmarks/results/soak-floor-warm-<run_id>.json`, so two runs never overwrite
each other.

### What this run does not prove

The full list of gaps is in [LIMITATIONS.md](LIMITATIONS.md), which is the
document that owns them. This run, specifically, says nothing about:

- **the voice path** — the session was text-only, and the build has no speech
  engine and no microphone;
- **the browser tab's working set** — that reading is the owner's, from the
  browser's task manager, and it is still outstanding;
- **the 8 GB floor** — the profile tag is `dev`, the result file records
  `7941 MB` of RAM, and the harness refuses to tag a run `floor` unless the
  machine is really capped to it, so no FLOOR claim comes from this run;
- **any other machine, day or session length** — it is one run, on one machine,
  with one model-less engine;
- **provider behaviour under load** — the provider was a local stub, so the
  turn traffic measures the server, not a provider.

## The end-to-end run

The end-to-end run was made on 2026-10-21, run id `2026-10-21T13-36-44Z`, on
the `dev` profile. It answers a different question from the soak: does the
harness carry a scripted session from the first spoken turn to the last tutor
audio sample, and write a result file the repository keeps?

It does not answer NFR-P1. Read the next paragraph before any number in this
section.

### Fake engines, a stub provider, and two processes

The run used **fake speech engines** and a **loopback stub provider**:

- the speech engines were the crate's own test doubles — the result file
  records the engine as `fake-stt`, version `test`, with no model checksum and
  no quantisation, because a fake engine loads no model;
- the provider was the harness's own stub, bound to `127.0.0.1`, so no key was
  spent and nothing left the machine;
- the audio was a generated tone from the `e2e-tone@1` fixture, not the
  owner's recorded speech.

The run is two processes, and the harness is the parent of both:

1. **The server phase.** The harness starts the real `tutor-server` release
   binary as a child process, gives it its own `.env` and its own data folder
   under the work directory, and drives a scripted text session against it
   over HTTP on loopback.
2. **The voice phase.** The harness starts a second child process — the
   `tutor-cli`, built with `--features test-support` — and runs the voice loop
   in it. That process reads the turns of the `e2e-tone@1` script, feeds the
   tone through the fake capture backend and the fake detector, and writes one
   JSON-lines result file, which the harness reads.

The two phases are two separate programs. The voice phase drives the voice loop
inside its own process, against the stub provider; it does not talk to the
server of the first phase, and the two phases share no session and no memory.
The result file carries the counters of both, and every latency distribution in
it comes from the voice phase.

**The numbers in this section do not measure NFR-P1.** They say how the harness
behaves with fake engines, over the real server, and a loopback provider. The
real end-to-end number needs the owner's F2 audio, the real speech engines on
Windows, the owner's provider and the owner's FLOOR machine, so NFR-P1's row
in the closing table is `open`.

### The run

| field | value |
|---|---|
| `suite` | `e2e` |
| `profile` | `dev` |
| `state` | `warm` |
| `fixture_set` | `e2e-tone@1` |
| `run_id` | `2026-10-21T13-36-44Z` |
| `samples` | `100` |
| `engine.id` | `fake-stt` |
| `engine.version` | `test` |
| `engine.model_sha256` | null |
| `engine.quantization` | null |
| `engine.threads` | `16` |

The machine, as the result file records it: an AMD Ryzen 7 4800H with Radeon
Graphics, 16 logical processors, **7941 MB of RAM**, Linux (Ubuntu 24.04).

### The counters

The first three counters are the voice phase's; the two `server_` counters are
the server phase's.

| counter | value |
|---|---|
| `turns` | `100` |
| `complete_turns` | `100` |
| `turn_failures` | `0` |
| `server_turns_completed` | `100` |
| `server_turn_failures` | `0` |
| `frames_dropped` | `0` |
| `inbox_dropped` | `0` |
| `utterances_dropped` | `0` |
| `recorder_dropped` | `0` |

Each phase made 100 turns, every voice turn was complete, no turn failed, and
nothing was dropped: no capture frame, no inbox item, no utterance, no
recorder write.

### The latency parts

Each distribution below carries 100 samples, so the repository's own rule
(`tools/bench/src/stats.rs`) gives them percentiles: at or above 100 samples a
distribution reports `count`, `min`, `p50`, `p95`, `p99` and `max`, and below
that it reports `count`, `min`, `median` and `max` and no tail percentile. The
soak's `rss_samples_mb` carries 1440 readings and is reported the same way. No
percentile in this report comes from a run with fewer than 100 samples.

| distribution (ms) | count | min | p50 | p95 | p99 | max |
|---|---|---|---|---|---|---|
| `endpoint_ms` | `100` | `678.449` | `680.766` | `682.623` | `682.898` | `683.064` |
| `stt_ms` | `100` | `0.195` | `0.283` | `0.387` | `0.536` | `0.543` |
| `llm_first_sentence_ms` | `100` | `0.615` | `0.794` | `1.061` | `1.166` | `1.416` |
| `tts_first_ms` | `100` | `0.082` | `0.111` | `0.141` | `0.328` | `0.507` |
| `e2e_ms` | `100` | `681.605` | `687.89` | `693.231` | `695.252` | `695.684` |

`e2e_ms` is the sum of a turn, over the turns that went through all five
parts. The three small parts are the fakes' own turnaround — the fake
recogniser answers without doing speech recognition, the fake synthesiser
answers without speaking, and the stub provider answers without a model — so
those figures describe the harness, not a speech engine or a provider.

### The decision

The harness runs end to end, over the real server, without a microphone and
without a key. That is what this run decides.

It decides nothing about NFR-P1, and it moves no other target: the profile is
`dev`, the engines are fakes, the provider is a stub and the audio is a
generated tone. NFR-P1 stays `open` in the closing table, and with it NFR-P2's
claim rule, so the README may not claim "3 seconds on 8 GB machines" on the
strength of this run.

### How to repeat it

```
sh scripts/e2e-run.sh [--turns N] [--fixture-set NAME] [--profile TAG] [--dry-run]
```

The wrapper builds the release server and the release voice client, runs
`bench e2e`, and keeps the run's log under `/var/tmp/lumingo-e2e/<run_id>`
(the OS temporary directory on Windows). `--dry-run` prints the three commands
it would run and runs nothing. `--profile TAG` says which profile the result
is tagged with: `dev` by default, and `floor` for a run on a machine that is
really capped to the floor profile. The harness refuses a `floor` tag on any
other machine, so the caller chooses the tag and the harness decides whether
it is allowed. Each run writes its own result file: a `dev` run writes
`benchmarks/results/e2e-dev-warm-<run_id>.json` and a `floor` run writes
`benchmarks/results/e2e-floor-warm-<run_id>.json`.

### What this run does not prove

- **the end-to-end latency of real speech** — the engines were fakes and the
  provider was a local stub, so NFR-P1 is not measured;
- **the 8 GB floor** — the profile tag is `dev` and no FLOOR run exists;
- **a 30-minute capture session** — the run made 100 scripted turns through a
  fake audio backend, and it has no playback-underrun counter, so it did not
  measure underruns;
- **the browser tab** — no browser took part in either phase;
- **a real provider** — no key was spent, so nothing here says how a provider
  behaves under a real session.

## PRD targets

Every PRD target and every line of the definition of done for v1, with what
was measured for it in this repository and one of three words:

- **met** — the target was measured here and the measurement passes it.
- **revised** — the target number was formally changed in a decision record in
  `docs/DECISIONS.md`. These runs wrote none, so no row carries this word.
- **open** — the target was not measured here.

The rows `DoD 1` to `DoD 10` are the ten lines of PRD section 13, the
definition of done for v1, in the order the PRD lists them.

| Target | What it says | Measured | Verdict |
|---|---|---|---|
| NFR-P1 | End-to-end latency, from the last speech sample to the first tutor audio sample: p95 at or under 3000 ms on DEV and on FLOOR, with a qualified provider, for utterances of 2 to 10 seconds. | Not measured. The end-to-end run used fake speech engines and a loopback stub provider, so its latency figures are the harness's own, not speech's. The number needs the owner's F2 audio, the real speech engines on Windows, the owner's provider and the owner's FLOOR machine. | open |
| NFR-P2 | The claim rule: the README may say "3 seconds on 8 GB machines" only if the simulated FLOOR p95 is at or under 2500 ms, or a real 8 GB device measures at or under 3000 ms. | Not measured. No FLOOR run exists and no real device was measured, so the rule has no number to weigh. | open |
| NFR-P3 | STT finalisation after end of speech: p95 at or under 700 ms on DEV and 1200 ms on FLOOR. | Not measured. The run's `stt_ms.p95 = 0.387` is the fake's own turnaround, not a speech engine's finalisation time, because the recogniser was the `fake-stt` engine. | open |
| NFR-P4 | First TTS audio for a first sentence of up to 15 words: p95 at or under 300 ms on DEV and 500 ms on FLOOR. | Not measured. The run's `tts_first_ms.p95 = 0.141` is the fake's own turnaround, not a speech engine's first audio, because the synthesiser was the `fake-tts` engine. | open |
| NFR-P5 | Audio: zero dropped capture frames and zero playback underruns in a 30-minute session. | Not measured. The run counted `frames_dropped = 0` dropped frames and `utterances_dropped = 0` dropped utterances over its `turns = 100` scripted turns, but it fed a generated tone through a fake audio backend, so it is not the capture session the target names. It has no playback-underrun counter at all, so it did not measure underruns either. | open |
| NFR-P6 | Memory on FLOOR during voice conversation: peak working set of the server process at or under 1.2 GB, and the UI tab at or under 300 MB. | Not measured. The soak's peak server working set was `rss_peak_mb = 169.734375`, but that run was a text-only session on the `dev` profile, not voice conversation on FLOOR, and it read no UI tab. | open |
| NFR-P7 | Disk: release zip at or under 100 MB, default model set at or under 1 GB. | Not measured. Neither run built a release zip or a model set, and neither run measured the disk. | open |
| NFR-P8 | Start of the program to "ready to talk": at or under 15 s on FLOOR with models already downloaded. | Not measured. Neither run timed the program's start to "ready to talk", and neither run had models on disk. | open |
| NFR-P9 | UI events: a transcript or tutor text event appears on screen within 100 ms of being sent by the server. | Not measured. No browser took part in either run, so no event-to-screen time was taken. | open |
| NFR-R1 | Stopping a session cancels all in-flight work within 300 ms. | Not measured. Neither run stopped a session with work in flight and timed the cancellation. | open |
| NFR-R2 | A two-hour session ends with working-set growth of the server under 10 percent after warm-up. | `working_set_growth_percent = 2.411086756699427` percent working-set growth, that is `working_set_growth_percent = 2.41` %, over the soak's `session_minutes = 120.02650251823334` minutes. | met |
| NFR-R3 | Every engine failure (model missing, load failure, out of memory, provider error) has a visible state and a recovery action. | Not measured. Neither run made an engine fail and looked for the visible state and the recovery action. | open |
| NFR-R4 | Structured LLM output is accepted only after local schema validation. Target validity after fallbacks and one repair: at least 98 percent with a qualified provider. | Not measured. The provider was the loopback stub, so no validity rate after fallbacks and one repair was measured. | open |
| NFR-R5 | A lost WebSocket reconnects by itself and the UI catches up to the current session state. | Not measured. Neither run dropped a WebSocket and watched it come back. | open |
| NFR-S1 | Outbound: all internet traffic comes from the server through one HTTP client with an allowlist: the active provider's base URL and, during setup only, the model download hosts. The browser UI contacts only its own local origin. | Not measured. Both runs talked to a loopback stub and made no outbound connection, so no allowlist was exercised. | open |
| NFR-S2 | Logs never contain learner text, prompts, responses, or keys at default log level. | Not measured. Neither run inspected log output for learner text, prompts, responses or keys. | open |
| NFR-S3 | Inbound: the server listens on the loopback address only. v1 has no option to listen on other addresses. | Not measured. Both runs drove the server over loopback; neither tried another address. | open |
| NFR-S4 | A web page from any other origin cannot start a session, read learner data, change settings, or cause the microphone to open. This is tested. | Not measured. The cross-origin tests are a server test suite, not a benchmark, and no browser took part in either run. | open |
| NFR-A1 | Keyboard access for all flows, visible focus, text scaling to 150 percent, transcripts for all audio. | Not measured. Accessibility is a property of the web app, and no benchmark run checks it. | open |
| NFR-B1 | Browsers: current Chrome and Edge are tested. Current Firefox is expected to work. The UI needs no special browser permission, because audio is handled by the server. | Not measured. No browser took part in either run, so no browser was tested. | open |
| NFR-I1 | UI strings in Indonesian and English from the first UI commit. No hard-coded user-facing text. | Not measured. The two languages in the interface are a property of the web app, and no benchmark run checks it. | open |
| NFR-M1 | Each engine sits behind a trait. Replacing the STT, TTS, VAD, phoneme, or LLM adapter does not touch the tutor or assessment crates. The server layer contains no tutoring logic, so a desktop shell can reuse the core later. | Not measured. The trait boundary is a property of the code, and no benchmark run checks it. | open |
| NFR-L1 | No dependency, model, or data source enters the build until it has a row in `docs/LICENSE_REGISTER.md` with status "ok". | Not measured. The licence register is a build gate, checked by `cargo deny` and the JavaScript licence check, not by a benchmark run. | open |
| DoD 1 | Gates G0 to G7 and GC in `docs/ROADMAP.md` are passed and recorded. | Not measured. The gates are recorded in the ROADMAP, and no benchmark run writes them. | open |
| DoD 2 | 180 units, 6 level checkpoints, the placement bank, and the free-mode banks pass `content-cli validate` with zero errors. | Not measured. The curriculum's own validator checks this, and no benchmark run does. | open |
| DoD 3 | `docs/BENCHMARK_REPORT.md` contains end-to-end results for DEV and FLOOR over at least 100 turns each, and NFR-P1 is met or formally revised in `docs/DECISIONS.md`. | Not measured in full. This report holds one end-to-end run of `turns = 100` turns on `dev` with fake engines; there is no FLOOR run, and NFR-P1 is neither met nor formally revised, because no decision record was written. | open |
| DoD 4 | The pronunciation engine has a validation report on speechocean762 and a documented threshold choice. | Not measured. The pronunciation engine's validation report is a separate deliverable, and the end-to-end run's audio was a generated tone. | open |
| DoD 5 | The network audit shows outbound traffic only to the configured provider during a full session, and only to listed model hosts during setup. The browser tab contacts only the local server. | Not measured. Both runs made no outbound connection at all, because the provider was a local stub, so there was no outbound traffic to audit. | open |
| DoD 6 | The cross-origin tests of NFR-S4 pass. | Not measured. The cross-origin tests are a server test suite, not a benchmark. | open |
| DoD 7 | Every row in `docs/LICENSE_REGISTER.md` used by the build has status "ok". `cargo deny` and the JavaScript license check pass in CI. | Not measured. The licence checks run in CI, not in a benchmark run. | open |
| DoD 8 | A fresh Windows 11 user account can unpack the release zip, run the program, set up, and complete unit A1-01 including the roleplay, the reading set, and the writing task, following only the README. | Not measured. This needs the owner's fresh account, the release zip and the README alone. | open |
| DoD 9 | `README.md`, `docs/PRIVACY.md`, `docs/MODELS.md`, and `docs/LIMITATIONS.md` exist and match the behaviour of the release build. | Not measured. The four documents exist in the repository, but whether they match the release build is a documentation check, not a benchmark. | open |
| DoD 10 | Tag `v1.0.0` exists with the release zip and checksums attached. | Not measured. The tag and the release zip are the owner's steps. | open |
