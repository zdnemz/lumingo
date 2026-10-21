#!/usr/bin/env node
// Compares the benchmark harness's contract with the app's copy of it.
//
// What this script IS: a reader of the two sides of a seam. The harness
// (`tools/bench`) writes the latency metric keys into its result file and
// decides the `floor` profile tag; the app (`crates/app-core`) writes the same
// keys into `perf_samples` and decides the same tag. The app cannot import
// the harness — the bench crate does not depend on `app-core` — so each side
// keeps its own copy of the names and the numbers. This script reads both
// sides and compares them with each other.
//
// What this script is NOT: a copy of the contract. It states no metric name
// and no floor value: every name and every number is derived from the sources
// it compares, so a third copy cannot drift here — that is the whole point of
// the check. The only number it writes down is the one a unit conversion is
// made of.
//
// The two seams it proves:
//   1. the latency metric names — the harness's result keys, the rows FR-V8
//      writes into `perf_samples` and the list the diagnostics reader reads
//      back are the same names, spelled the same;
//   2. the floor rule — the harness's `FLOOR_MAX_RAM_MB` in MiB is the app's
//      `FLOOR_MAX_RAM_BYTES` in bytes once the conversion is recomputed, and
//      the two core counts are the same number.
//
// A source this cannot read is a broken source and exits 2: a check that
// cannot see one side cannot say the two agree.
//
// Exit codes:
//   0  the two sides agree
//   1  the two sides disagree (one line per difference on stderr)
//   2  a source could not be read, or the contract could not be read out of it
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

// The repository root, found from this script's own path, so the script works
// from any working directory.
const ROOT = fileURLToPath(new URL("../", import.meta.url));

// The two sides of the seam. The harness's result file names the metrics it
// writes; the app's recorder writes the same names into `perf_samples`; the
// app's diagnostics reader reads them back. The floor rule is stated by the
// harness's profile and by the app's hardware module.
const HARNESS_RESULT = "tools/bench/src/e2e.rs";
const APP_PERF = "crates/app-core/src/perf.rs";
const APP_DIAGNOSTICS = "crates/app-core/src/diagnostics.rs";
const APP_HARDWARE = "crates/app-core/src/hardware.rs";
const HARNESS_PROFILE = "tools/bench/src/profile.rs";

// A MiB in bytes. The harness counts memory in MiB and the app counts it in
// bytes, so this factor is what ties the two floor numbers together — the
// numbers themselves are read from the sources.
const BYTES_PER_MIB = 1024n * 1024n;

/** A source's text, read from the repository root. */
function read(path) {
  return readFileSync(join(ROOT, path), "utf8");
}

/**
 * A source without its comments, so a comment cannot add a name or a number.
 *
 * The scanner walks the text once and copies string literals as they are, so
 * a `//` inside a string stays part of the string and only a real comment is
 * dropped.
 */
function stripComments(text) {
  let out = "";
  let index = 0;
  while (index < text.length) {
    const two = text.slice(index, index + 2);
    if (two === "//") {
      while (index < text.length && text[index] !== "\n") index += 1;
      continue;
    }
    if (two === "/*") {
      const end = text.indexOf("*/", index + 2);
      index = end === -1 ? text.length : end + 2;
      continue;
    }
    if (text[index] === '"') {
      const start = index;
      index += 1;
      while (index < text.length) {
        if (text[index] === "\\") {
          index += 2;
          continue;
        }
        if (text[index] === '"') {
          index += 1;
          break;
        }
        index += 1;
      }
      out += text.slice(start, index);
      continue;
    }
    out += text[index];
    index += 1;
  }
  return out;
}

/**
 * The latency metric names a source states, in the order they first appear.
 *
 * A metric name is a string literal that ends in `_ms`: the harness's result
 * keys, the app's `perf_samples` metric constants and the diagnostics
 * reader's list are all written that way. The list is derived from the
 * source, never written down here, so this script cannot become the third
 * copy of the names that drifts like the other two.
 */
function metricNames(text) {
  const names = [];
  for (const match of text.matchAll(/"([a-z][a-z0-9_]*_ms)"/g)) {
    if (!names.includes(match[1])) names.push(match[1]);
  }
  return names;
}

/**
 * The value of a Rust integer constant, or null when the source states none
 * under that name. A name that no longer exists is not a value of zero: the
 * caller reports the missing constant instead of comparing against nothing.
 */
function constant(text, name) {
  const pattern = new RegExp(`(?:pub\\s+)?const\\s+${name}\\s*:\\s*u(?:32|64)\\s*=\\s*([0-9_]+)\\s*;`);
  const match = pattern.exec(text);
  return match === null ? null : BigInt(match[1].replace(/_/g, ""));
}

/** The differences between two lists of metric names. */
function compareNames(pathA, namesA, pathB, namesB) {
  const problems = [];
  if (namesA.length !== namesB.length) {
    problems.push(
      `${pathA} names ${namesA.length} metrics where ${pathB} names ${namesB.length}`,
    );
  }
  for (const name of namesA) {
    if (!namesB.includes(name)) {
      problems.push(`${pathA} names "${name}", which ${pathB} does not name`);
    }
  }
  for (const name of namesB) {
    if (!namesA.includes(name)) {
      problems.push(`${pathB} names "${name}", which ${pathA} does not name`);
    }
  }
  return problems;
}

function main() {
  const paths = [HARNESS_RESULT, APP_PERF, APP_DIAGNOSTICS, APP_HARDWARE, HARNESS_PROFILE];
  const sources = new Map();
  for (const path of paths) {
    let text;
    try {
      text = read(path);
    } catch (error) {
      console.error(`bench contract check: cannot read ${path}: ${error.message}`);
      process.exitCode = 2;
      return;
    }
    sources.set(path, stripComments(text));
  }

  // The three lists of metric names. Each is derived from its own source and
  // the lists are compared with each other; none of them is compared with a
  // list written down here.
  const harnessNames = metricNames(sources.get(HARNESS_RESULT));
  const perfNames = metricNames(sources.get(APP_PERF));
  const diagnosticsNames = metricNames(sources.get(APP_DIAGNOSTICS));
  for (const [path, names] of [
    [HARNESS_RESULT, harnessNames],
    [APP_PERF, perfNames],
    [APP_DIAGNOSTICS, diagnosticsNames],
  ]) {
    if (names.length === 0) {
      console.error(`bench contract check: ${path} states no metric name`);
      process.exitCode = 2;
      return;
    }
  }

  const problems = [
    ...compareNames(APP_PERF, perfNames, HARNESS_RESULT, harnessNames),
    ...compareNames(APP_DIAGNOSTICS, diagnosticsNames, HARNESS_RESULT, harnessNames),
  ];

  // The floor rule: the harness's MiB, the app's bytes, and the conversion
  // between them recomputed rather than copied.
  const harnessRamMb = constant(sources.get(HARNESS_PROFILE), "FLOOR_MAX_RAM_MB");
  const appRamBytes = constant(sources.get(APP_HARDWARE), "FLOOR_MAX_RAM_BYTES");
  const harnessCores = constant(sources.get(HARNESS_PROFILE), "FLOOR_MAX_LOGICAL_PROCESSORS");
  const appCores = constant(sources.get(APP_HARDWARE), "FLOOR_MAX_LOGICAL_CORES");
  for (const [path, name, value] of [
    [HARNESS_PROFILE, "FLOOR_MAX_RAM_MB", harnessRamMb],
    [APP_HARDWARE, "FLOOR_MAX_RAM_BYTES", appRamBytes],
    [HARNESS_PROFILE, "FLOOR_MAX_LOGICAL_PROCESSORS", harnessCores],
    [APP_HARDWARE, "FLOOR_MAX_LOGICAL_CORES", appCores],
  ]) {
    if (value === null) {
      console.error(`bench contract check: ${path} states no ${name}`);
      process.exitCode = 2;
      return;
    }
  }
  const recomputed = harnessRamMb * BYTES_PER_MIB;
  if (recomputed !== appRamBytes) {
    problems.push(
      `${APP_HARDWARE}: FLOOR_MAX_RAM_BYTES is ${appRamBytes} where ${HARNESS_PROFILE}: ` +
        `FLOOR_MAX_RAM_MB is ${harnessRamMb} MiB (${harnessRamMb} x 1024 x 1024 = ${recomputed})`,
    );
  }
  if (harnessCores !== appCores) {
    problems.push(
      `${APP_HARDWARE}: FLOOR_MAX_LOGICAL_CORES is ${appCores} where ${HARNESS_PROFILE}: ` +
        `FLOOR_MAX_LOGICAL_PROCESSORS is ${harnessCores}`,
    );
  }

  if (problems.length > 0) {
    console.error(
      "The benchmark harness and the app must agree on the contract between them. These do not:",
    );
    for (const problem of problems) console.error(`  ${problem}`);
    process.exitCode = 1;
    return;
  }
  console.log(
    `Bench contract check passed (${harnessNames.length} metric names on both sides, one floor rule).`,
  );
}

try {
  main();
} catch (error) {
  console.error(`bench contract check: internal error: ${error.message}`);
  process.exitCode = 2;
}
