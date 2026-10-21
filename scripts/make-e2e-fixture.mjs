#!/usr/bin/env node
// Writes the end-to-end fixture: a tone, and the script that feeds it.
//
// `bench e2e` drives its voice phase with a recording, because the build
// container has no microphone and the default build has no speech engine.
// This script writes the two files that recording needs: a 220 Hz tone, and
// a script of turns that point at it.
//
// What the tone is not: it is not a person speaking, and nothing measured
// from it says anything about how a person speaks. It is the signal the
// crate's own `speech_audio` double makes - 220 Hz, peak 0.4, at 16 kHz -
// frozen into a file, so the harness feeds the voice loop exactly what the
// unit tests feed it and every timing the harness reads is the loop's own.
//
// The level is chosen for the fake voice-activity detector, which calls a
// frame speech when its root-mean-square is 0.05 or more. A 220 Hz tone at
// peak 0.4 has a root-mean-square of about 0.28, so every frame of the
// recording is speech, with a wide margin over the threshold.
//
// Exit codes:
//   0  the files were written, or --check found them already correct
//   1  --check found a file that is missing, differs, or names a recording
//      that is not there
//   2  internal error
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

// The repository root, found from this script's own path, so the script works
// from any working directory.
const ROOT = fileURLToPath(new URL("../", import.meta.url));

// The folder the fixture lives in. It is the only folder the generator
// writes in.
const FIXTURE_DIR = "benchmarks/fixtures/e2e";

// The two files this script owns.
const WAV_PATH = `${FIXTURE_DIR}/tone-2s.wav`;
const SCRIPT_PATH = `${FIXTURE_DIR}/script.txt`;

// The tone, pinned to the shape the crate's own `speech_audio` double makes:
// 220 Hz at 16 kHz, peak 0.4, two seconds, as 16 bit PCM in one channel.
//
// Two seconds at 220 Hz is 440 whole cycles, so the recording begins and
// ends at a zero crossing and no click is fed to the loop at either end.
const SAMPLE_RATE = 16_000;
const CHANNELS = 1;
const BITS = 16;
const TONE_HZ = 220;
const TONE_MS = 2_000;
const PEAK = 0.4;

// The script, and the turns in it.
//
// A `wav:` line names a recording that is fed through the voice-activity
// detector and the recogniser as if it came from the microphone, and the path
// is relative to the script's own folder. The harness asks for the number of
// turns it wants, and a script shorter than that is repeated, so the turns
// here are the one recording repeated.
const SCRIPT = `# The turns of the end-to-end voice phase.
#
# One turn per line. A \`wav:\` line names a recording that is fed through the
# voice-activity detector and the recogniser as if it came from the
# microphone; the path is relative to this file. Lines starting with # are
# comments, and blank lines are ignored.
#
# The recording is a 220 Hz tone, not speech. It is loud enough for the fake
# detector to call it speech, so the harness can measure the loop's timings
# without a microphone and without a speech engine. The harness asks for the
# number of turns it wants and this script is repeated to fill them.
wav: tone-2s.wav
wav: tone-2s.wav
wav: tone-2s.wav
`;

/**
 * The recording, as WAV bytes.
 *
 * The header is the plain 44 byte one: RIFF, WAVE, a 16 byte `fmt ` chunk
 * and the samples, which is the shape the other fixtures in
 * `benchmarks/fixtures/f1` have and the shape `tutor-cli` reads.
 */
function deriveWav() {
  const frames = (SAMPLE_RATE * TONE_MS) / 1000;
  const data = Buffer.alloc(frames * 2);
  for (let index = 0; index < frames; index += 1) {
    // The phase is reduced to one sample period with integer arithmetic, so
    // the sine is never asked for a large angle and the bytes are the same on
    // every machine.
    const phase = ((index * TONE_HZ) % SAMPLE_RATE) / SAMPLE_RATE;
    const value = Math.round(PEAK * Math.sin(2 * Math.PI * phase) * 32_767);
    data.writeInt16LE(value, index * 2);
  }

  const header = Buffer.alloc(44);
  header.write("RIFF", 0, "ascii");
  header.writeUInt32LE(36 + data.length, 4);
  header.write("WAVE", 8, "ascii");
  header.write("fmt ", 12, "ascii");
  header.writeUInt32LE(16, 16); // the size of the fmt chunk
  header.writeUInt16LE(1, 20); // PCM, not float
  header.writeUInt16LE(CHANNELS, 22);
  header.writeUInt32LE(SAMPLE_RATE, 24);
  header.writeUInt32LE(SAMPLE_RATE * CHANNELS * (BITS / 8), 28); // bytes a second
  header.writeUInt16LE(CHANNELS * (BITS / 8), 32); // bytes a frame
  header.writeUInt16LE(BITS, 34);
  header.write("data", 36, "ascii");
  header.writeUInt32LE(data.length, 40);
  return Buffer.concat([header, data]);
}

/**
 * The `wav:` lines of a script, with the line they are on.
 *
 * The parsing is the one `tutor-cli` does (`tools/tutor-cli/src/script.rs`):
 * a line is trimmed, an empty line and a line starting with `#` are ignored,
 * and a line starting with `wav:` names a recording. A relative path is
 * relative to the script's own folder.
 */
function wavLines(script) {
  const turns = [];
  script.split(/\r?\n/).forEach((line, index) => {
    const trimmed = line.trim();
    if (trimmed === "" || trimmed.startsWith("#") || !trimmed.startsWith("wav:")) return;
    turns.push({ number: index + 1, name: trimmed.slice("wav:".length).trim() });
  });
  return turns;
}

/**
 * What is wrong with the fixture on disk, as a list of sentences.
 *
 * The recordings a script names are looked for where the script names them,
 * not where the generator put them: a run reads the script and the recording
 * it names, and a run that cannot find the recording measures nothing.
 */
function problems(wav, script) {
  const found = [];

  const wavFile = join(ROOT, WAV_PATH);
  if (!existsSync(wavFile)) {
    found.push(`${WAV_PATH}: the file is not there`);
  } else if (!readFileSync(wavFile).equals(wav)) {
    found.push(`${WAV_PATH}: the file differs from what this script writes`);
  }

  const scriptFile = join(ROOT, SCRIPT_PATH);
  if (!existsSync(scriptFile)) {
    found.push(`${SCRIPT_PATH}: the file is not there`);
  } else {
    const onDisk = readFileSync(scriptFile, "utf8");
    if (onDisk !== script) {
      found.push(`${SCRIPT_PATH}: the file differs from what this script writes`);
    }
    for (const turn of wavLines(onDisk)) {
      if (turn.name === "") {
        found.push(`${SCRIPT_PATH}: line ${turn.number} is a wav: line with no path`);
      } else if (!existsSync(resolve(dirname(scriptFile), turn.name))) {
        found.push(`${SCRIPT_PATH}: line ${turn.number} names a recording that is not there: ${turn.name}`);
      }
    }
  }

  return found;
}

/** Writes the two files, and nothing outside the fixture folder. */
function write(wav, script) {
  for (const [path, bytes] of [
    [WAV_PATH, wav],
    [SCRIPT_PATH, script],
  ]) {
    if (!path.startsWith(`${FIXTURE_DIR}/`)) throw new Error(`refusing to write ${path}`);
    const full = join(ROOT, path);
    mkdirSync(dirname(full), { recursive: true });
    writeFileSync(full, bytes);
    console.log(path);
  }
}

/** The command line. */
function parseArgs(argv) {
  const options = { check: false };
  for (const arg of argv) {
    if (arg === "--check") options.check = true;
    else throw new Error(`unknown argument: ${arg}`);
  }
  return options;
}

function main() {
  const options = parseArgs(process.argv.slice(2));
  const wav = deriveWav();

  if (options.check) {
    const found = problems(wav, SCRIPT);
    if (found.length > 0) {
      console.error("The e2e fixture must be what this script generates. These are not:");
      for (const line of found) console.error(`  ${line}`);
      console.error("Run `node scripts/make-e2e-fixture.mjs` and commit what it writes.");
      return 1;
    }
    console.log("E2E fixture check passed.");
    return 0;
  }

  write(wav, SCRIPT);
  return 0;
}

try {
  process.exitCode = main();
} catch (error) {
  console.error(`make-e2e-fixture: internal error: ${error.message}`);
  process.exitCode = 2;
}
