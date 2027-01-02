# Lumingo

**An open-source desktop tutor for practising English at your own pace.**

[Explore Lumingo](https://lumingo-web.vercel.app/) · [Installation guide](docs/INSTALL.md) · [Privacy](docs/PRIVACY.md)

Follow a lesson, read at your level, revise your writing, or chat with Lumi.
The app runs on your own computer and supports English and Indonesian. Guided
lessons work without an AI key. Free chat and checked writing use an AI provider
you connect.

Lumingo is built in Rust with [GPUI](https://gpui.rs). The interface and learning
engine run in one desktop process. The project page introduces the app and publishes
a snapshot of its documentation.

## Why Lumingo

- **Runs on your machine, not someone's server.** One program and an SQLite
  file. There is no project backend, no account, no analytics, and no update
  check.
- **Four skills, not one.** Every unit trains listening, speaking, reading, and
  writing, and each skill gets its own estimate.
- **Your own AI provider.** Bring a key and a base URL for any
  OpenAI-compatible or Anthropic-compatible endpoint. Text is the only thing
  that leaves the machine.
- **A light, not a gradebook.** Lumi's light shows how much you have practised.
  It never stands for a level.
- **Honest estimates.** Levels are computed on your computer from your recorded
  work, always labelled as estimates, with confidence and an evidence
  drill-down. Pronunciation feedback is experimental and says so.
- **A floor, not a gaming rig.** 8 GB of RAM, 4 threads, CPU only, no GPU.

## What stays where

- Your voice stays on your device. Audio is handled by the program on this
  computer and never reaches the network.
- Text is sent to the AI provider you choose: what you type, what is written
  down from your speech, your writing drafts, and the lesson context inside the
  prompts.
- Your API key is saved in plain text in a file on this computer
  (`providers.toml` in the program's data folder), or read from `.env`. It is
  sent only to the base URL of the profile you use.
- Raw audio is not kept.
- Your name, device information, and usage statistics never leave this computer.
  There is no analytics and no update check.

## Estimates, not a verdict

Level estimates are computed on your computer from your recorded work and are
always labelled as estimates. Pronunciation feedback is experimental. A free-mode
session or a generated item never counts toward an estimate.

## Status

Lumingo is in early development. The repository includes all 30 A1 units and
additional A2 lessons. The full course is planned to cover A1 through C2, with
180 units. The owner is still reviewing the course material.

The desktop app includes guided lessons, a writing workshop, graded reading,
text chat, progress and settings. Voice-enabled packages download three speech
models from Settings after showing their licences (about 307 MB total).
Interactive testing with a real microphone remains pending.

The [release workflow](.github/workflows/release.yml) builds packages for Windows,
macOS and Linux, opens each app for 25 seconds, and verifies that it finds the
bundled lessons. These runs produce build artifacts during development.
[Limitations](docs/LIMITATIONS.md) lists the remaining manual checks, and
[Environment](docs/ENVIRONMENT.md) records the systems used for testing.

## How it works

- **One session at a time.** The engine runs one session and one turn at a time.
- **Validated model output.** Every structured model answer is checked against
  a JSON Schema in `contracts/` before use. A capability probe finds the
  strongest structured-output mode a provider supports, with a fallback ladder
  and local validation.
- **Evidence first.** Attempts are stored with their evidence, and estimates
  are computed from the stored attempts. No model output sets or states a
  level, and free-mode work never counts toward one.

## Get started

For a packaged build, follow the [installation guide](docs/INSTALL.md). To run
from source, you need [Rust](https://rustup.rs) 1.100.1 (pinned in `rust-toolchain.toml`). On
Ubuntu the window also needs a few system headers, listed in
`docs/ENVIRONMENT.md`.

```sh
cargo run --release -p lumingo-desktop -- --curriculum-dir curriculum/units
```

The app opens on the home screen, and the example lesson needs no AI. When a
feature needs one, the app shows how to connect it. `--data-dir` changes where
the database and the provider file live (`%LOCALAPPDATA%\Lumingo` on Windows).

The provider can also come from a file: copy `.env.example` to `.env` in the
folder you start the app from and fill in `TUTOR_LLM_PROTOCOL`,
`TUTOR_LLM_BASE_URL`, `TUTOR_LLM_MODEL` and `TUTOR_LLM_API_KEY`. `.env` is
ignored by git.

### Try the tutor from the command line

The command-line client plays the same engine the app runs:

```sh
# Check the provider: auth, streaming, structured output, first-token time.
cargo run -p tutor-cli -- probe

# Play the example A1 unit to its checkpoint; no provider needed.
cargo run -p tutor-cli -- unit run curriculum/examples/a1-u01.example.json \
  --script tools/tutor-cli/scripts/a1-u01-responses.json --offline

# A text conversation with analysis, stored in the database.
cargo run -p tutor-cli -- chat --text --analysis --turns 10
```

Real microphone, speakers, and speech models need the off-by-default `voice`
feature of the desktop app. Run `node scripts/sherpa-lib.mjs` once before that
build: it fetches the native speech library and leaves its GPL part out. To try
the screens without models, `--features pretend-voice` puts beeps and a
fixed list of sentences in their place.

The speech models themselves are not in this repository or the release. The
engine downloads one on request, with a resumable transfer and a SHA-256 check,
once the manifest names a real file. See `docs/MODELS.md`.

## Repository layout

| Path | What it is |
|---|---|
| `apps/desktop` | The desktop app: every screen, the design tokens and Lumi |
| `crates/app-core` | Lifecycle, sessions, providers, storage wiring: everything the app calls |
| `crates/tutor-engine` | Chat, unit player, workshop, reading, practice, rubric scoring |
| `crates/assessment-engine` | Deterministic scoring, text metrics, level estimates |
| `crates/llm-client` | Both wire protocols, the capability probe, the structured-output ladder |
| `crates/speech`, `crates/audio-io`, `crates/pron-engine` | VAD, STT and TTS, audio I/O, and pronunciation scoring behind features |
| `crates/storage` | SQLite through sqlx, migrations, repositories |
| `crates/curriculum`, `crates/game`, `crates/model-manager` | Unit schema and validators, the game layer, model downloads |
| `tools/tutor-cli`, `tools/content-cli`, `tools/bench` | Command-line tutor, content validator, benchmarks |
| `curriculum/` | The unit schema, the catalogs, the syllabuses for all six levels, the available units and the rules for writing more |
| `contracts/` | JSON Schemas every model output is validated against |

## Privacy, in one table

| Leaves the machine | Stays on the machine |
|---|---|
| The prompts (your text, transcripts, drafts, and lesson context) and the tutor's replies, to the provider you configured | Audio, transcripts, attempts, estimates, and the database |
| The key, to the provider's base URL, as its sign-in header | The API key, in a plain-text file you own |
| Nothing else | The last 50 requests and responses, in the program's memory |

Model downloads start from the hosts the manifest names: `github.com` and
`huggingface.co`, listed in `models/manifest.toml`. The rule the download path
enforces is on the URL, not on the host: every URL, and every redirect target,
must be HTTPS, plain HTTP is allowed only for the loopback address, and a URL
that carries credentials is refused. A redirect is checked with that same rule
and then followed, so the path does not pin the host: a redirect may reach
another HTTPS host. The licence for the model is shown and accepted first, and
each file is verified against the SHA-256 recorded in the manifest. Three
entries of `models/manifest.toml` can be downloaded. The others are a
`candidate` with an empty `files` list, and such an entry is refused before any
request is made.

The program keeps the last 50 requests and responses in its memory (bodies over
16 KiB are cut and flagged). They hold your words, because your words are in the
requests; they are not written to disk and not part of the export.

## Development

The pre-commit hook (husky and lint-staged) formats the staged files and then
runs the same checks as CI. After cloning, install the hook tooling once:

```
pnpm install
```

`sh scripts/verify.sh` runs the checks on demand. While iterating,
`LUMINGO_PRECOMMIT=quick git commit ...` runs six checks only:
`scripts/check-case-collisions.mjs`, `scripts/check-docs.mjs`,
`scripts/check-benchmark-report.mjs docs/BENCHMARK_REPORT.md`,
`scripts/check-bench-contract.mjs`,
`cargo fmt --all -- --check` and `scripts/check-license-register.mjs`. It leaves
out clippy, the tests and the dependency licence check, so a quick commit can
still fail CI. `git commit --no-verify` skips the hook; CI still runs every
check. Focused runs work too: `cargo test -p tutor-engine` for one crate.

Units are JSON files that must pass the content validator:

```sh
cargo run -p content-cli -- validate curriculum/units
```

Deeper documents: `docs/ENVIRONMENT.md` (versions and the machines things were
built and tested on), `docs/GRAMMAR_CHECK.md` (what the grammar checker catches
and misses), `docs/OWNER_RELEASE.md` (the
owner's release steps), and `docs/LICENSE_REGISTER.md`
(every third-party item and its terms).

## Licenses

- Code: Apache-2.0 (`LICENSE`).
- Curriculum content written for this project: CC BY-SA 4.0 (`LICENSE-CONTENT`).
- Third-party items and their terms: `docs/LICENSE_REGISTER.md`.
