# Lumingo 1.0.0

Lumingo 1.0.0 is the English tutor for Windows, macOS and Linux. This note is the
text of the release, so it says what the zips contain and what has and has not
been checked.

## What is in this release

- **Version:** `1.0.0`.
- **Windows 11, 64-bit:** `lumingo-1.0.0-windows-x64.zip`.
- **macOS 12 or newer, both chips:** `lumingo-1.0.0-macos-universal.zip`.
- **Linux, 64-bit, as new as Ubuntu 24.04:** `lumingo-1.0.0-linux-x64.zip`.
- **In every zip:** the program (`lumingo.exe`, `Lumingo.app` or `lumingo`), the
  lessons (`curriculum/units` and `curriculum/catalogs`), `models/manifest.toml`,
  `LICENSE`, `LICENSE-CONTENT`, `NOTICE` and `README.md`. The Windows and Linux
  zips also have `.env.example`.
- **Checksums:** `checksums.txt`, in `sha256sum` format: one line per zip.

Lumingo is an English tutor that runs on your own computer, in its own window:
lessons for listening, reading and writing, a writing workshop, graded reading
and free chat, in English and Indonesian.

## Known limits

- **The program is unsigned.** Windows and macOS warn on the first start.
  [INSTALL.md](INSTALL.md) says how to open it anyway.
- **The course is not finished.** The zips hold the units that are written so far.
  The owner has not reviewed them yet.
- **The speech models are not in the zips.** Until its three models are downloaded
  (Settings, then Voice, about 307 MB), the tutor does not listen or speak. Every
  address and every redirect of a download has to be `https`.
- **The `3000 ms` end-to-end latency target is unmeasured.** No latency figure
  is claimed, and `Gate G1` is not met.
- **The release workflow has not run.** Nobody has seen the macOS build, and only
  a build made on Linux has been opened on Windows.

## What has been checked

- **The workspace test suite** (`cargo test --workspace`), on Linux.
- **The window, by hand,** on Ubuntu under a virtual X11 display with a software
  renderer: every screen in both languages, light and dark, with the largest
  text and with the smallest window.
- **The Linux zip:** unpacked and opened on Ubuntu under a virtual display, where
  it stayed open and found every lesson.

## What has not been checked

- **The published Windows binary.** A build made on Linux opened on Windows 11
  and showed its main screens. The one the workflow makes has not been run.
- **The macOS build,** in any way. It is made only by the workflow.
- **The clean-account walk** on a computer that never had Lumingo: unpack, check
  the sum, run the program, finish a unit, connect an AI.
- **The live network capture.** What leaves the machine has not been shown on
  the network. See [PRIVACY.md](PRIVACY.md).
- **A real 8 GB device day,** and a screen reader.
- **The microphone and the speakers.** The speech engines and the three models
  have run on Linux and on Windows 11, with a sentence that the program said and
  then wrote down itself. Nobody has spoken to it yet. See
  [MODELS.md](MODELS.md).

[OWNER_RELEASE.md](OWNER_RELEASE.md) holds the owner's steps.
[LIMITATIONS.md](LIMITATIONS.md) has the full list of known limits.

## Install

1. Download the zip for your system and unpack it into a folder.
2. Open `lumingo.exe` on Windows, `Lumingo.app` on macOS, or run `./lumingo` in a
   terminal on Linux.
3. To chat or have a text checked, connect an AI in Settings. On Windows and Linux
   the settings `TUTOR_LLM_PROTOCOL`, `TUTOR_LLM_BASE_URL`, `TUTOR_LLM_MODEL` and
   `TUTOR_LLM_API_KEY` in a `.env` file work too.

The full guide is in [INSTALL.md](INSTALL.md).
