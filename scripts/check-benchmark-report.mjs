#!/usr/bin/env node
// Fails when the benchmark report does not cover every PRD target.
//
// What this script IS: a reader of `docs/BENCHMARK_REPORT.md`. It finds the
// closing `## PRD targets` table and checks that every PRD non-functional
// requirement and every line of the PRD's definition of done has a row, that
// every row's verdict is one of the three words the plan allows — met,
// revised, open — and that every cell a reader looks at is filled and holds
// no placeholder.
//
// What this script is NOT: a check that the numbers are true. It does not read
// the result files, it does not run the harness, and it cannot know whether a
// value in the report is the value its result file holds. A clean run means
// the table is complete and every cell is filled — read it that way.
//
// Exit codes:
//   0  the table covers every target and every cell is filled
//   1  violations found (one line per offender on stderr)
//   2  the report could not be read, or the script was called without a path
import { readFileSync } from "node:fs";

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

/** The violations a report's PRD-target table carries. */
function check(text, path) {
  const violations = [];
  const section = sectionLines(text.split(/\r?\n/));
  if (section === null) {
    violations.push(`${path}: has no "${SECTION}" section`);
    return violations;
  }
  const runs = tableRuns(section);
  if (runs.length === 0) {
    violations.push(`${path}: the "${SECTION}" section has no table`);
    return violations;
  }
  const run = runs[0];
  const header = cells(run[0]);
  if (!header || header.join(" | ") !== COLUMNS.join(" | ")) {
    const found = header ? header.join(" | ") : "";
    violations.push(`${path}: the table's header is "${found}", not "${COLUMNS.join(" | ")}"`);
    return violations;
  }
  if (run.length < 2 || !isSeparator(run[1])) {
    violations.push(`${path}: the table has no separator row under its header`);
    return violations;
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
  }

  for (const target of TARGETS) {
    const count = seen.get(target) ?? 0;
    if (count === 0) violations.push(`${path}: has no row for ${target}`);
    else if (count > 1) violations.push(`${path}: has ${count} rows for ${target}`);
  }
  return violations;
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
  const violations = check(text, path);
  if (violations.length > 0) {
    console.error("The benchmark report must cover every PRD target. These do not:");
    for (const violation of violations) console.error(`  ${violation}`);
    process.exitCode = 1;
    return;
  }
  console.log(`Benchmark report check passed (${TARGETS.length} targets, every row filled).`);
}

try {
  main();
} catch (error) {
  console.error(`benchmark report check: internal error: ${error.message}`);
  process.exitCode = 2;
}
