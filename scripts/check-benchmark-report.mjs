#!/usr/bin/env node
// Fails when the benchmark report does not cover every PRD target, or when a
// number in its soak section, its end-to-end section or its closing table has
// drifted from the result file it names.
//
// What this script IS: a reader of `docs/BENCHMARK_REPORT.md`.
//   1. It finds the closing `## PRD targets` table and checks that every PRD
//      non-functional requirement and every line of the PRD's definition of
//      done has a row, that every row's verdict is one of the three words the
//      plan allows — met, revised, open — and that every cell a reader looks
//      at is filled and holds no placeholder.
//   2. It finds the result files in the report's own header table, resolves
//      them against the repository root, and holds the soak section's numbers
//      to the soak result file. Every row of the field, checkpoint and
//      sample-distribution tables whose label names a key of that file must
//      equal the key's value — numbers numerically and exactly, strings as
//      strings. Every inline number the section's prose quotes must be a value
//      the file holds: the value itself, a correct rounding at the precision
//      the section wrote, or the difference of two values the file holds. The
//      roundings and the differences are worked out from the file at run time;
//      no number is written down here, so this script cannot drift the way
//      the numbers it polices do. A number written in a unit the file never
//      records — the PRD's ceiling of `1.2 GB`, where the file holds MB — is a
//      threshold quoted from the PRD, which the report's own opening says it
//      is, and not a reading of this run; it is skipped and counted.
//   3. It holds the end-to-end section's numbers to the end-to-end result
//      file, which it takes from the same header table and follows by the
//      header table's own link to the section. Every row of the field and
//      counter tables whose label names a key of that file — a top-level
//      field, a key under `metrics`, a dotted path such as `engine.id` — must
//      equal the key's value. The latency table is a table of distributions:
//      a row whose label names a distribution — a key of the file whose value
//      is an object — holds, in every column whose header names a key of that
//      object, that key's value, so a cell holds the statistic its own column
//      names, read out of the distribution itself. The statistic names are the
//      distribution's own keys and the metric names are the file's own keys;
//      none of them is written down here. Every distribution the file holds
//      must be measured by the section, so a table that has lost a row or a
//      column fails rather than comparing less.
//   4. It holds the closing table's Measured column to the same two result
//      files. Every number in a Measured cell must sit inside a bound
//      measurement — a code span of the form `<metric> = <number>` or
//      `<metric>.<statistic> = <number>` — whose metric names a key of one of
//      those files and whose number is that key's value, or a rounding of it
//      worked out from the file at run time. The metric name comes from the
//      cell, the statistic name from the distribution's own keys and the value
//      from the file, so no measured value, metric name or statistic name is
//      written down here. A number in the cell bound to no metric is a
//      threshold quoted from the PRD or a typo, not a measurement of this run.
//      A cell with no measurement must say it was not measured, and a row may
//      not claim `met` while its own cell says it was not measured.
//
// What this script is NOT: a judge of the verdicts, or of the PRD's own
// thresholds. It holds the closing table's numbers to the result files, and
// the rule that a row may not claim `met` while its own cell says it was not
// measured closes the cheap half of the verdict rule; deciding whether a
// measurement passes a threshold needs the PRD's numbers, which the
// repository does not track. The table's "What it says" column is the PRD's
// own text and is not checked, and the prose around a bound number can still
// misdescribe it: this check binds numbers, not claims.
//
// Exit codes:
//   0  the table covers every target, every cell is filled, and the soak,
//      end-to-end and closing-table numbers are the ones their result files
//      hold
//   1  violations found (one line per offender on stderr)
//   2  the report or a result file could not be read, or the script was called
//      without a path
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { dirname, resolve } from "node:path";

// The repository root: the parent of the scripts directory. The report names
// its result files relative to the root, so they are resolved against it and
// not against the caller's directory.
const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "..");

// Every target the table must carry: the PRD's non-functional requirements
// (PRD section 6) and the ten lines of the PRD's definition of done for v1
// (PRD section 13). The definition-of-done rows are named `DoD 1` to `DoD 10`,
// in the order the PRD lists them.
const TARGETS = [
  "NFR-P1", "NFR-P2", "NFR-P3", "NFR-P4", "NFR-P5",
  "NFR-P6", "NFR-P7", "NFR-P8", "NFR-P9",
  "NFR-R1", "NFR-R2", "NFR-R3", "NFR-R4", "NFR-R5",
  "NFR-S1", "NFR-S2", "NFR-S3", "NFR-S4",
  "NFR-A1", "NFR-B1", "NFR-I1", "NFR-M1", "NFR-L1",
  "DoD 1", "DoD 2", "DoD 3", "DoD 4", "DoD 5",
  "DoD 6", "DoD 7", "DoD 8", "DoD 9", "DoD 10",
];

// The three words a verdict may be, and nothing else.
const VERDICTS = ["met", "revised", "open"];

// The columns the table must carry, in this order.
const COLUMNS = ["Target", "What it says", "Measured", "Verdict"];

// The heading the table lives under.
const SECTION = "## PRD targets";

// The words that mean a cell was never filled in.
const PLACEHOLDERS = [
  { pattern: /\bTODO\b/i, token: "TODO" },
  { pattern: /\bTBD\b/i, token: "TBD" },
  { pattern: /\bTBC\b/i, token: "TBC" },
  { pattern: /\[PRICE\]/i, token: "[PRICE]" },
  { pattern: /\blorem\b/i, token: "lorem" },
  { pattern: /\bXXX\b/i, token: "XXX" },
  { pattern: /\?{2,}/, token: "??" },
];

// The cells that say nothing at all, however they are spelled.
const EMPTY_CELLS = new Set([
  "", "-", "--", "---", "—", "–", "?", "??", "n/a", "na", "none", "null", "nil",
  "unknown", "placeholder", "todo", "tbd", "tbc", "xxx", "lorem", "ipsum",
]);

// The units a report may write that the result files spell differently.
const UNIT_ALIASES = {
  "%": "percent",
  "pct": "percent",
  "min": "minutes",
  "mins": "minutes",
  "sec": "seconds",
  "s": "seconds",
};

/** The cells of a table row, without the outer pipes. */
function cells(line) {
  const trimmed = line.trim();
  if (!trimmed.startsWith("|")) return null;
  const inner = trimmed.replace(/^\|/, "").replace(/\|$/, "");
  return inner.split(/(?<!\\)\|/).map((cell) => cell.trim().replace(/\\\|/g, "|"));
}

/** Whether a line is the separator row under a table's header. */
function isSeparator(line) {
  const row = cells(line);
  return row !== null && row.length > 0 && row.every((cell) => /^:?-+:?$/.test(cell));
}

/** The lines that follow the `## PRD targets` heading, up to the next heading. */
function sectionLines(lines) {
  const start = lines.findIndex((line) => line.trim() === SECTION);
  if (start === -1) return null;
  const rest = [];
  for (const line of lines.slice(start + 1)) {
    if (/^#{1,6}\s/.test(line)) break;
    rest.push(line);
  }
  return rest;
}

/** The table rows of a section, grouped into the contiguous runs they form. */
function tableRuns(lines) {
  const runs = [];
  let current = [];
  for (const line of lines) {
    if (line.trim().startsWith("|")) {
      current.push(line);
    } else if (current.length > 0) {
      runs.push(current);
      current = [];
    }
  }
  if (current.length > 0) runs.push(current);
  return runs;
}

/** The violations a report's PRD-target table carries, and the rows it read.
 *  The rows come back so the closing table's Measured column can be held to
 *  the result files without this table's own rules being read a second time.
 */
function check(text, path) {
  const violations = [];
  const rows = [];
  const section = sectionLines(text.split(/\r?\n/));
  if (section === null) {
    violations.push(`${path}: has no "${SECTION}" section`);
    return { violations, rows };
  }
  const runs = tableRuns(section);
  if (runs.length === 0) {
    violations.push(`${path}: the "${SECTION}" section has no table`);
    return { violations, rows };
  }
  const run = runs[0];
  const header = cells(run[0]);
  if (!header || header.join(" | ") !== COLUMNS.join(" | ")) {
    const found = header ? header.join(" | ") : "";
    violations.push(`${path}: the table's header is "${found}", not "${COLUMNS.join(" | ")}"`);
    return { violations, rows };
  }
  if (run.length < 2 || !isSeparator(run[1])) {
    violations.push(`${path}: the table has no separator row under its header`);
    return { violations, rows };
  }

  const seen = new Map();
  for (const line of run.slice(2)) {
    const row = cells(line);
    if (!row || row.length !== 4) {
      const count = row ? row.length : 0;
      violations.push(`${path}: a table row has ${count} cells, not 4: "${line.trim()}"`);
      continue;
    }
    const [target, says, measured, verdict] = row;
    if (!TARGETS.includes(target)) {
      violations.push(`${path}: names a target "${target}" that is not a PRD target`);
      continue;
    }
    seen.set(target, (seen.get(target) ?? 0) + 1);
    for (const [label, cell] of [["What it says", says], ["Measured", measured]]) {
      if (cell === "") {
        violations.push(`${path}: the row for ${target} has an empty "${label}" cell`);
        continue;
      }
      if (EMPTY_CELLS.has(cell.toLowerCase())) {
        violations.push(`${path}: the row for ${target} has an empty "${label}" cell`);
        continue;
      }
      for (const placeholder of PLACEHOLDERS) {
        if (placeholder.pattern.test(cell)) {
          violations.push(
            `${path}: the row for ${target} has the placeholder ${placeholder.token} in its "${label}" cell`,
          );
        }
      }
    }
    if (!VERDICTS.includes(verdict)) {
      violations.push(
        `${path}: the row for ${target} has the verdict "${verdict}", which is not one of ${VERDICTS.join(", ")}`,
      );
    }
    // A row whose Measured cell says something is a row the closing-table
    // rule can read. An empty cell is already a violation above, and there is
    // nothing to compare in it.
    if (measured !== "" && !EMPTY_CELLS.has(measured.toLowerCase())) {
      rows.push({ target, measured, verdict });
    }
  }

  for (const target of TARGETS) {
    const count = seen.get(target) ?? 0;
    if (count === 0) violations.push(`${path}: has no row for ${target}`);
    else if (count > 1) violations.push(`${path}: has ${count} rows for ${target}`);
  }
  return { violations, rows };
}

// The numbers, and where they come from.

/** The report's header table: the one that names each suite's result file. */
function headerTable(lines) {
  for (const run of tableRuns(lines)) {
    const head = cells(run[0]);
    if (head && head.some((cell) => /result file/i.test(cell))) return run;
  }
  return null;
}

/** Each suite's result file, as the header table names it. */
function resultFiles(header) {
  const entries = [];
  for (const line of header.slice(2)) {
    const row = cells(line);
    if (row === null || row.length < 3) continue;
    const suite = row[0].replace(/[`*]/g, "").trim();
    const anchor = /#([\w-]+)/.exec(row[1]);
    const file = /`([^`]+)`/.exec(row[2]);
    if (suite === "" || file === null) continue;
    entries.push({ suite, anchor: anchor ? anchor[1] : null, file: file[1] });
  }
  return entries;
}

/** The anchor a heading's link would carry. */
function slug(heading) {
  return heading.toLowerCase().replace(/[^\w\s-]/g, "").trim().replace(/\s+/g, "-");
}

/** The lines of the section a link points at, with the line numbers they sit on. */
function linkedSection(lines, anchor) {
  let start = -1;
  let level = 0;
  lines.forEach((line, index) => {
    if (start !== -1) return;
    const heading = /^(#{1,6})\s+(.*)$/.exec(line);
    if (heading && slug(heading[2]) === anchor) {
      start = index;
      level = heading[1].length;
    }
  });
  if (start === -1) return null;
  const body = [];
  for (let index = start + 1; index < lines.length; index += 1) {
    const heading = /^(#{1,6})\s/.exec(lines[index]);
    if (heading && heading[1].length <= level) break;
    body.push({ line: index + 1, text: lines[index] });
  }
  return body;
}

/** Every leaf of a result file, as the dotted path that names it. */
function fileKeys(value, prefix = "") {
  if (value !== null && typeof value === "object" && !Array.isArray(value)) {
    const keys = [];
    for (const [name, child] of Object.entries(value)) {
      keys.push(...fileKeys(child, prefix ? `${prefix}.${name}` : name));
    }
    return keys;
  }
  return [{ path: prefix, value }];
}

/** Every object of a result file, as the dotted path that names it. The
 *  leaves above cannot find these: a distribution is an object, so it has no
 *  leaf of its own. */
function fileObjects(value, prefix = "") {
  const objects = [];
  if (value !== null && typeof value === "object" && !Array.isArray(value)) {
    for (const [name, child] of Object.entries(value)) {
      const path = prefix ? `${prefix}.${name}` : name;
      objects.push({ path, value: child });
      objects.push(...fileObjects(child, path));
    }
  }
  return objects;
}

/** Whether a value is a distribution: an object whose every own value is a
 *  number. The statistics a report may quote from it are its own keys, so
 *  the rule for a distribution needs no list of statistic names written
 *  down. The values must be its own: a container of distributions holds
 *  objects, not statistics, and is not one. */
function isDistribution(value) {
  if (value === null || typeof value !== "object" || Array.isArray(value)) return false;
  const entries = Object.entries(value);
  return entries.length > 0
    && entries.every(([, child]) => typeof child === "number" && Number.isFinite(child));
}

/** How a name in a report finds its key: the path as written, the top-level
 *  field, the key under `metrics`, or the one key in the file whose name is
 *  the last segment of the path. */
function makeLookup(keys) {
  const byPath = new Map(keys.map((key) => [key.path, key]));
  return (name) => {
    if (byPath.has(name)) return byPath.get(name);
    if (byPath.has(`metrics.${name}`)) return byPath.get(`metrics.${name}`);
    const leaves = keys.filter((key) => key.path.split(".").pop() === name);
    return leaves.length === 1 ? leaves[0] : null;
  };
}

/** Whether a key names a unit: `rss_peak_mb` names MB, and so does every key
 *  under it. */
function namesUnit(path, unit) {
  const segments = path.split(".");
  const suffix = new RegExp(`_${unit}$`, "i");
  if (suffix.test(segments[segments.length - 1])) return true;
  return segments.length > 1 && suffix.test(segments[segments.length - 2]);
}

/** The unit a span writes, in the spelling the keys use. */
function normaliseUnit(unit) {
  if (!unit) return null;
  const lower = unit.toLowerCase();
  return UNIT_ALIASES[lower] ?? lower;
}

/** The key names a row label names: the code spans in it and the bare
 *  identifiers, so a label that says `count` names the same key a label that
 *  says `rss_samples_mb.count` does. */
function labelNames(label) {
  const spans = [...label.matchAll(/`([^`]+)`/g)].map((match) => match[1]);
  const bare = label.replace(/`[^`]*`/g, " ").match(/[A-Za-z_][A-Za-z0-9_]*(?:\.[A-Za-z_][A-Za-z0-9_]*)*/g) ?? [];
  return [...new Set([...spans, ...bare])];
}

/** A cell's text without the code marks around it. */
function stripCode(text) {
  const span = /^`([^`]+)`$/.exec(text.trim());
  return span ? span[1] : text.replace(/`/g, "").trim();
}

/** The decimals a number was written with: the precision a rounding must hit. */
function decimalsOf(text) {
  const dot = text.indexOf(".");
  return dot === -1 ? 0 : text.length - dot - 1;
}

/** A value rounded to a number of decimals, the way a report writes one. */
function roundedTo(value, decimals) {
  return Number(value.toFixed(Math.max(0, Math.min(decimals, 100))));
}

/** Whether a code span is a measurement: a number, a number with a unit, or
 *  `<metric> = <number>`. */
function parseMeasurement(text) {
  const trimmed = text.trim();
  const metric = /^([A-Za-z_][A-Za-z0-9_.]*)\s*=\s*(-?\d+(?:\.\d+)?)$/.exec(trimmed);
  if (metric) {
    return {
      kind: "metric",
      metric: metric[1],
      number: Number(metric[2]),
      decimals: decimalsOf(metric[2]),
    };
  }
  const plain = /^(-?\d+(?:\.\d+)?)(?:\s*([A-Za-z%]+))?$/.exec(trimmed);
  if (plain) {
    return {
      kind: "number",
      number: Number(plain[1]),
      unit: normaliseUnit(plain[2]),
      decimals: decimalsOf(plain[1]),
    };
  }
  return null;
}

/** The differences of two values, which a report may quote as a movement. */
function differences(candidates) {
  const out = [];
  for (let i = 0; i < candidates.length; i += 1) {
    for (let j = i + 1; j < candidates.length; j += 1) {
      out.push(Math.abs(candidates[i].value - candidates[j].value));
    }
  }
  return out;
}

/** Whether a measurement is a value the file holds: the value itself, a
 *  correct rounding of it at the precision the report wrote, or the difference
 *  of two values it holds. */
function holds(measurement, numbers, lookup) {
  if (measurement.kind === "metric") {
    const key = lookup(measurement.metric);
    if (key === null || typeof key.value !== "number") return { ok: false };
    const ok = key.value === measurement.number
      || roundedTo(key.value, measurement.decimals) === measurement.number;
    return { ok, value: key.value, path: key.path };
  }
  // A number with a unit is a reading of the file's own unit; a number in a
  // unit the file never records is a threshold quoted from the PRD, and the
  // report says so in its own opening, so it is not a measurement of this run.
  const candidates = measurement.unit === null
    ? numbers
    : numbers.filter((candidate) => namesUnit(candidate.path, measurement.unit));
  if (candidates.length === 0) return { ok: false, skip: true };
  const ok = candidates.some((candidate) => candidate.value === measurement.number)
    || candidates.some((candidate) => roundedTo(candidate.value, measurement.decimals) === measurement.number)
    || differences(candidates).includes(measurement.number);
  return { ok };
}

/** Whether a cell holds a value, the way the file holds it. */
function cellHolds(text, value) {
  if (typeof value === "number") {
    const measurement = parseMeasurement(text);
    return measurement !== null && measurement.number === value;
  }
  if (value === null) return text.toLowerCase() === "null";
  if (typeof value === "boolean") return text.toLowerCase() === String(value);
  return text === String(value);
}

/** How a value is written in a violation: the way the file writes it. */
function formatValue(value) {
  return typeof value === "string" ? JSON.stringify(value) : String(value);
}

/** The tables of a section, with the line every row sits on. */
function tablesOf(body) {
  const tables = [];
  let current = null;
  for (const entry of body) {
    const row = cells(entry.text);
    if (row !== null) {
      if (current === null) current = { rows: [] };
      current.rows.push({ line: entry.line, text: entry.text, cells: row });
    } else if (current !== null) {
      tables.push(current);
      current = null;
    }
  }
  if (current !== null) tables.push(current);
  return tables;
}

/** The inline code spans of a line. */
function spansOf(text) {
  return [...text.matchAll(/`([^`]+)`/g)].map((match) => match[1]);
}

/** The violations a soak section's numbers carry, and what it compared. */
function checkNumbers(body, file, fileLabel, reportPath) {
  const violations = [];
  const keys = fileKeys(file);
  const lookup = makeLookup(keys);
  const numbers = keys.filter((key) => typeof key.value === "number" && Number.isFinite(key.value));
  const compared = { rows: 0, spans: 0, skippedRows: 0, skippedSpans: 0 };
  const tableLines = new Set();

  /** Every inline number of a piece of text is a measurement of this run. */
  function checkSpans(text, line) {
    for (const span of spansOf(text)) {
      const measurement = parseMeasurement(span);
      if (measurement === null) continue;
      const result = holds(measurement, numbers, lookup);
      if (result.skip) {
        compared.skippedSpans += 1;
        continue;
      }
      compared.spans += 1;
      if (!result.ok) {
        violations.push(
          `${reportPath}: line ${line}: "${span}" is not a value ${fileLabel} holds${result.value === undefined ? "" : ` (it holds ${formatValue(result.value)} for ${result.path})`}`,
        );
      }
    }
  }

  // The tables: a row whose label names a key of the file must hold that key's
  // value. A label that names no key is not a measurement row.
  for (const table of tablesOf(body)) {
    const header = table.rows[0];
    const labelValue = header.cells.length === 2
      && table.rows.length > 1
      && isSeparator(table.rows[1].text);
    for (const row of table.rows.slice(labelValue ? 2 : 0)) {
      tableLines.add(row.line);
      if (!labelValue || row.cells.length !== 2) continue;
      const label = row.cells[0];
      const value = stripCode(row.cells[1]);
      const named = labelNames(label)
        .map((name) => ({ name, key: lookup(name) }))
        .filter((entry) => entry.key !== null);
      if (named.length === 0) {
        compared.skippedRows += 1;
        // The row is not a measurement row, but a number in its value cell is
        // still a number the section quotes, so it is checked as a span.
        checkSpans(row.cells[1], row.line);
        continue;
      }
      compared.rows += 1;
      const values = new Set(named.map((entry) => JSON.stringify(entry.key.value)));
      if (values.size > 1) {
        violations.push(
          `${reportPath}: line ${row.line}: the row "${label}" names keys with different values: ${named.map((entry) => `${entry.name} = ${formatValue(entry.key.value)}`).join(", ")}`,
        );
        continue;
      }
      const key = named[0].key;
      if (!cellHolds(value, key.value)) {
        violations.push(
          `${reportPath}: line ${row.line}: the row "${label}" holds "${value}", but ${fileLabel} holds ${formatValue(key.value)} for ${key.path}`,
        );
      }
    }
  }

  // The prose: every inline number is a measurement of this run.
  let fenced = false;
  for (const entry of body) {
    if (/^\s*(```|~~~)/.test(entry.text)) {
      fenced = !fenced;
      continue;
    }
    if (fenced || tableLines.has(entry.line)) continue;
    checkSpans(entry.text, entry.line);
  }

  if (compared.rows + compared.spans === 0) {
    violations.push(
      `${reportPath}: the soak section was compared with nothing: no row names a key of ${fileLabel} and no number is quoted. The check would pass without reading a single value.`,
    );
  }
  return { violations, compared };
}

/** The violations an end-to-end section's numbers carry, and what it
 *  compared.
 *
 *  The soak's own checker is left exactly as it was written, so this rule
 *  stands beside it rather than inside it: the two share the comparison
 *  helpers — the exact numeric comparison, the run-time rounding and
 *  difference tolerance, the lookup of a name to a key — but a change to one
 *  section's rules cannot reach the other's. What this adds is the
 *  distribution table, whose rows name a distribution each and whose columns
 *  name that distribution's own statistics.
 */
function checkEndToEndNumbers(body, file, fileLabel, reportPath) {
  const violations = [];
  const keys = fileKeys(file);
  const lookup = makeLookup(keys);
  const distributions = fileObjects(file).filter((entry) => isDistribution(entry.value));
  const distributionLookup = makeLookup(distributions);
  const numbers = keys.filter((key) => typeof key.value === "number" && Number.isFinite(key.value));
  const compared = { rows: 0, distributionCells: 0, spans: 0, skippedRows: 0, skippedSpans: 0 };
  const covered = new Set();
  const tableLines = new Set();

  /** Every inline number of a piece of text is a measurement of this run. */
  function checkSpans(text, line) {
    for (const span of spansOf(text)) {
      const measurement = parseMeasurement(span);
      if (measurement === null) continue;
      const result = holds(measurement, numbers, lookup);
      if (result.skip) {
        compared.skippedSpans += 1;
        continue;
      }
      compared.spans += 1;
      if (!result.ok) {
        violations.push(
          `${reportPath}: line ${line}: "${span}" is not a value ${fileLabel} holds${result.value === undefined ? "" : ` (it holds ${formatValue(result.value)} for ${result.path})`}`,
        );
      }
    }
  }

  // The tables: a row whose label names a key of the file must hold that key's
  // value, and a label that names no key is not a measurement row. A table
  // with more than two columns is a table of distributions: each of its rows
  // names a distribution, and each of its columns names a statistic of that
  // distribution.
  for (const table of tablesOf(body)) {
    const header = table.rows[0];
    const labelValue = header.cells.length === 2
      && table.rows.length > 1
      && isSeparator(table.rows[1].text);
    const separator = table.rows.findIndex((row, index) => index > 0 && isSeparator(row.text));
    const rows = labelValue
      ? table.rows.slice(2)
      : table.rows.slice(separator === -1 ? 1 : separator + 1);
    for (const row of rows) {
      tableLines.add(row.line);
      if (labelValue) {
        if (row.cells.length !== 2) continue;
        const label = row.cells[0];
        const value = stripCode(row.cells[1]);
        const named = labelNames(label)
          .map((name) => ({ name, key: lookup(name) }))
          .filter((entry) => entry.key !== null);
        if (named.length === 0) {
          compared.skippedRows += 1;
          // The row is not a measurement row, but a number in its value cell is
          // still a number the section quotes, so it is checked as a span.
          checkSpans(row.cells[1], row.line);
          continue;
        }
        compared.rows += 1;
        for (const entry of named) covered.add(entry.key.path);
        const values = new Set(named.map((entry) => JSON.stringify(entry.key.value)));
        if (values.size > 1) {
          violations.push(
            `${reportPath}: line ${row.line}: the row "${label}" names keys with different values: ${named.map((entry) => `${entry.name} = ${formatValue(entry.key.value)}`).join(", ")}`,
          );
          continue;
        }
        const key = named[0].key;
        if (!cellHolds(value, key.value)) {
          violations.push(
            `${reportPath}: line ${row.line}: the row "${label}" holds "${value}", but ${fileLabel} holds ${formatValue(key.value)} for ${key.path}`,
          );
        }
        continue;
      }
      // A distribution row: the statistics it is compared against are the
      // distribution's own keys, so none of them is written down here.
      const label = row.cells[0];
      const distribution = labelNames(label)
        .map((name) => distributionLookup(name))
        .find((entry) => entry !== null);
      if (distribution === null) {
        compared.skippedRows += 1;
        continue;
      }
      compared.rows += 1;
      const statistics = distribution.value;
      for (let column = 1; column < row.cells.length; column += 1) {
        const cell = row.cells[column];
        if (cell === undefined) continue;
        const name = stripCode(header.cells[column] ?? "");
        const statistic = labelNames(name).find((key) => Object.hasOwn(statistics, key));
        if (statistic === undefined) continue;
        const path = `${distribution.path}.${statistic}`;
        covered.add(path);
        compared.distributionCells += 1;
        const value = stripCode(cell);
        if (!cellHolds(value, statistics[statistic])) {
          violations.push(
            `${reportPath}: line ${row.line}: the row "${label}" holds "${value}" in its "${name}" column, but ${fileLabel} holds ${formatValue(statistics[statistic])} for ${path}`,
          );
        }
      }
    }
  }

  // The prose: every inline number is a measurement of this run.
  let fenced = false;
  for (const entry of body) {
    if (/^\s*(```|~~~)/.test(entry.text)) {
      fenced = !fenced;
      continue;
    }
    if (fenced || tableLines.has(entry.line)) continue;
    checkSpans(entry.text, entry.line);
  }

  // Every distribution the file holds must be measured by the section: each of
  // its statistics must be compared somewhere — as a row of its own, or as a
  // column of a row that names the distribution. A distribution the section
  // does not measure is one the section has dropped, and the check must fail
  // rather than compare less.
  for (const distribution of distributions) {
    const statistics = Object.keys(distribution.value);
    const missing = statistics.filter((name) => !covered.has(`${distribution.path}.${name}`));
    if (missing.length === 0) continue;
    if (missing.length === statistics.length) {
      violations.push(
        `${reportPath}: the end-to-end section does not measure the distribution ${distribution.path}`,
      );
      continue;
    }
    for (const name of missing) {
      violations.push(
        `${reportPath}: the end-to-end section does not measure ${distribution.path}.${name}`,
      );
    }
  }

  if (compared.rows + compared.distributionCells + compared.spans === 0) {
    violations.push(
      `${reportPath}: the end-to-end section was compared with nothing: no row names a key of ${fileLabel}, no distribution cell was compared and no number is quoted. The check would pass without reading a single value.`,
    );
  }
  return { violations, compared };
}

/** The digit runs of a piece of text, and the character before each. */
function digitRuns(text) {
  return [...text.matchAll(/\d+(?:\.\d+)*/g)].map((match) => ({
    text: match[0],
    index: match.index,
    before: match.index === 0 ? "" : text[match.index - 1],
  }));
}

/** The characters that make a digit run part of a name rather than a number:
 *  a digit run inside an identifier — a letter, an underscore, an `@`, a `/`
 *  or a `-` before it — is part of the name, not a reading. */
const NAME_CHARACTER = /[A-Za-z_@\/-]/;

/** Whether a digit run is a number the report writes rather than part of a
 *  name. */
function isNumber(run) {
  return !NAME_CHARACTER.test(run.before);
}

/** The violations the closing table's Measured cells carry, and what it
 *  compared.
 *
 *  The closing table is where a reader looks up what was measured for each
 *  PRD target, so every number in a Measured cell must say which metric it
 *  came from: a bound measurement, a code span of the form
 *  `<metric> = <number>` or `<metric>.<statistic> = <number>`. The metric
 *  name comes from the cell, the statistic name from the distribution's own
 *  keys and the value from the result file, so nothing measured is written
 *  down here and this rule cannot drift the way the numbers it polices do. A
 *  number in the cell bound to no metric is a threshold quoted from the PRD
 *  or a typo, not a measurement of this run.
 */
function checkClosingTable(rows, files, reportPath) {
  const violations = [];
  const compared = { cells: 0, bindings: 0 };
  const lookups = [...files.values()].map((entry) => ({
    label: entry.label,
    lookup: makeLookup(fileKeys(entry.data)),
  }));

  for (const row of rows) {
    const { target, measured, verdict } = row;
    compared.cells += 1;

    // The cell's bound measurements, and the parts of the cell they cover.
    const bindings = [];
    const covered = [];
    for (const span of measured.matchAll(/`([^`]+)`/g)) {
      const measurement = parseMeasurement(span[1]);
      if (measurement === null || measurement.kind !== "metric") continue;
      bindings.push(measurement);
      covered.push([span.index, span.index + span[0].length]);
    }

    for (const measurement of bindings) {
      const found = lookups
        .map((entry) => ({ label: entry.label, key: entry.lookup(measurement.metric) }))
        .filter((entry) => entry.key !== null);
      if (found.length === 0) {
        violations.push(
          `${reportPath}: the row for ${target} binds "${measurement.metric}" to ${measurement.number}, but no result file the report names holds a metric by that name`,
        );
        continue;
      }
      const values = new Set(found.map((entry) => JSON.stringify(entry.key.value)));
      if (values.size > 1) {
        violations.push(
          `${reportPath}: the row for ${target} binds "${measurement.metric}" to ${measurement.number}, but the result files hold it with different values: ${found.map((entry) => `${entry.label} holds ${formatValue(entry.key.value)} for ${entry.key.path}`).join("; ")}`,
        );
        continue;
      }
      const { key, label } = found[0];
      if (typeof key.value !== "number" || !Number.isFinite(key.value)) {
        violations.push(
          `${reportPath}: the row for ${target} binds "${measurement.metric}" to ${measurement.number}, but ${label} holds ${formatValue(key.value)} for ${key.path}, which is not a number`,
        );
        continue;
      }
      compared.bindings += 1;
      const ok = key.value === measurement.number
        || roundedTo(key.value, measurement.decimals) === measurement.number;
      if (!ok) {
        violations.push(
          `${reportPath}: the row for ${target} has a Measured cell that binds "${measurement.metric}" to ${measurement.number}, but ${label} holds ${formatValue(key.value)} for ${key.path}`,
        );
      }
    }

    // Every other number in the cell is a number the report quotes that no
    // metric holds: a threshold of the PRD's own, or a typo.
    for (const run of digitRuns(measured)) {
      if (!isNumber(run)) continue;
      if (covered.some(([start, end]) => run.index >= start && run.index < end)) continue;
      violations.push(
        `${reportPath}: the row for ${target} has a Measured cell with the number "${run.text}", which is bound to no measurement`,
      );
    }

    // A cell with no measurement must say it was not measured, and a row may
    // not claim `met` while its own cell says it was not measured.
    const saysNotMeasured = /not measured/i.test(measured);
    if (bindings.length === 0 && !saysNotMeasured) {
      violations.push(
        `${reportPath}: the row for ${target} has a Measured cell that carries no measurement and does not say it was not measured`,
      );
    }
    if (verdict === "met" && saysNotMeasured) {
      violations.push(
        `${reportPath}: the row for ${target} claims "met" while its own Measured cell says it was not measured`,
      );
    }
  }

  if (compared.cells === 0) {
    violations.push(
      `${reportPath}: the closing table's Measured column was compared with nothing: it has no cell to read. The check would pass without reading a single value.`,
    );
  }
  if (compared.bindings === 0) {
    violations.push(
      `${reportPath}: the closing table's Measured column carries no bound measurement, so the check would pass without reading a single value.`,
    );
  }
  return { violations, compared };
}

function main() {
  const path = process.argv[2];
  if (!path) {
    console.error("usage: node scripts/check-benchmark-report.mjs <report path>");
    process.exitCode = 2;
    return;
  }
  let text;
  try {
    text = readFileSync(path, "utf8");
  } catch (error) {
    console.error(`benchmark report check: cannot read ${path}: ${error.message}`);
    process.exitCode = 2;
    return;
  }
  const lines = text.split(/\r?\n/);

  // The result files the report names, read before anything is checked: a
  // check that cannot read its source must never exit 0.
  const header = headerTable(lines);
  const entries = header === null ? [] : resultFiles(header);
  const files = new Map();
  for (const entry of entries) {
    const absolute = resolve(REPO_ROOT, entry.file);
    let raw;
    try {
      raw = readFileSync(absolute, "utf8");
    } catch (error) {
      console.error(`benchmark report check: cannot read the result file ${entry.file}: ${error.message}`);
      process.exitCode = 2;
      return;
    }
    let data;
    try {
      data = JSON.parse(raw);
    } catch (error) {
      console.error(`benchmark report check: the result file ${entry.file} is not JSON: ${error.message}`);
      process.exitCode = 2;
      return;
    }
    files.set(entry.suite, { data, label: entry.file });
  }

  const table = check(text, path);
  const violations = [...table.violations];

  const soak = files.get("soak");
  let compared = { rows: 0, spans: 0, skippedRows: 0, skippedSpans: 0 };
  if (header === null) {
    violations.push(`${path}: has no header table naming the result files`);
  } else if (soak === undefined) {
    violations.push(`${path}: the header table names no soak suite`);
  } else {
    const entry = entries.find((candidate) => candidate.suite === "soak");
    const body = entry && entry.anchor ? linkedSection(lines, entry.anchor) : null;
    if (body === null) {
      violations.push(`${path}: the header table links to a soak section that is not in the report`);
    } else {
      const numbers = checkNumbers(body, soak.data, soak.label, path);
      violations.push(...numbers.violations);
      compared = numbers.compared;
    }
  }

  const e2e = files.get("e2e");
  let e2eCompared = { rows: 0, distributionCells: 0, spans: 0, skippedRows: 0, skippedSpans: 0 };
  if (header !== null) {
    if (e2e === undefined) {
      violations.push(`${path}: the header table names no e2e suite`);
    } else {
      const entry = entries.find((candidate) => candidate.suite === "e2e");
      const body = entry && entry.anchor ? linkedSection(lines, entry.anchor) : null;
      if (body === null) {
        violations.push(`${path}: the header table links to an e2e section that is not in the report`);
      } else {
        const numbers = checkEndToEndNumbers(body, e2e.data, e2e.label, path);
        violations.push(...numbers.violations);
        e2eCompared = numbers.compared;
      }
    }
  }

  // The closing table's Measured column: every number in it bound to the
  // metric it was read from. Without a result file to read, the rule cannot
  // run, and the missing header table is already a violation above.
  let closingCompared = { cells: 0, bindings: 0 };
  if (files.size > 0) {
    const closing = checkClosingTable(table.rows, files, path);
    violations.push(...closing.violations);
    closingCompared = closing.compared;
  }

  if (violations.length > 0) {
    console.log(
      `Benchmark report check compared ${compared.rows} rows and ${compared.spans} spans with ${soak ? soak.label : "no result file"} (${compared.skippedRows} rows and ${compared.skippedSpans} spans skipped), and ${e2eCompared.rows} rows, ${e2eCompared.distributionCells} distribution cells and ${e2eCompared.spans} spans with ${e2e ? e2e.label : "no result file"} (${e2eCompared.skippedRows} rows and ${e2eCompared.skippedSpans} spans skipped), and the closing table's ${closingCompared.cells} Measured cells with ${closingCompared.bindings} bound measurements.`,
    );
    console.error("The benchmark report must cover every PRD target and quote the numbers its result files hold. These do not:");
    for (const violation of violations) console.error(`  ${violation}`);
    process.exitCode = 1;
    return;
  }
  console.log(
    `Benchmark report check passed (${TARGETS.length} targets, every row filled; soak numbers: ${compared.rows} rows and ${compared.spans} spans held to ${soak.label}, ${compared.skippedRows} rows and ${compared.skippedSpans} spans skipped; end-to-end numbers: ${e2eCompared.rows} rows, ${e2eCompared.distributionCells} distribution cells and ${e2eCompared.spans} spans held to ${e2e.label}, ${e2eCompared.skippedRows} rows and ${e2eCompared.skippedSpans} spans skipped; closing table: ${closingCompared.cells} Measured cells and ${closingCompared.bindings} bound measurements held to the result files).`,
  );
}

try {
  main();
} catch (error) {
  console.error(`benchmark report check: internal error: ${error.message}`);
  process.exitCode = 2;
}
