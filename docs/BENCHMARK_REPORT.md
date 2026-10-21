# Benchmark report

This is the report of the one soak run that has been made. Every number below
was read out of its result file,
`benchmarks/results/soak-dev-warm-2026-10-21T07-07-51Z.json`, and nothing here
is an estimate, a target or a projection. The run answers one question: does
the server's working set stay flat over a long session, which is PRD NFR-R2.
It answers nothing about speech, latency or an 8 GB machine; those gaps are
listed at the end and in [LIMITATIONS.md](LIMITATIONS.md).

## What was measured, and how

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

## The checkpoints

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

## The verdict

**NFR-R2 is met.** The measured growth is
`working_set_growth_percent = 2.411086756699427`, that is **2.41 %** against
the target of under `10.0 %`. The growth was below the threshold that would
have triggered a leak hunt, so none was run; this is not a clean bill of health
for a different workload, it is the absence of a trigger on this one.

NFR-R2's growth clause is the only claim this run makes. NFR-P6's ceiling of
`1.2 GB` for the peak working set on the FLOOR profile is a different number,
measured on a different profile, and this run is evidence for neither the
ceiling nor the floor.

## The sample distribution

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

## How to repeat it

The acceptance command, run from the repository root:

```
cargo run -p bench --release -- soak --minutes 120
```

The wrapper that builds the server first, keeps the log, and writes the result
into `benchmarks/results/`:

```
sh scripts/soak-run.sh [--minutes N] [--dry-run]
```

`--minutes N` shortens the run; `--dry-run` prints the commands and runs
nothing. The work directory defaults to `/var/tmp/lumingo-soak/<run_id>` (the
OS temporary directory on Windows), and it holds the server's `.env`, its data
folder and `soak.log`. Each run writes its own result file,
`benchmarks/results/soak-dev-warm-<run_id>.json`, so two runs never overwrite
each other.

## What this run does not prove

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
