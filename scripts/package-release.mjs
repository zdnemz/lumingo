// The release packaging script.
//
// Writes <out>/lumingo-<version>-<platform>.zip: the program, the lessons and
// what has to travel with them. On Windows and Linux the program looks for
// `curriculum/` and `models/` next to itself. For macOS the same files become
// `Lumingo.app`, signed on the spot without an identity: a Mac with an Apple
// chip refuses a program that has no signature at all.
//
// The archive is written here, byte by byte: no platform zip tool, so every
// system makes it the same way, and the program keeps its right to run. Every
// entry carries a fixed timestamp (1980-01-01 00:00:00), so the same inputs
// always give a byte-identical zip.
//
// The script reads the files it lists and nothing else: no secret file, no
// network, and nothing is written outside --out.
//
// Exit codes: 0 the zip was written; 1 a usage or input error (a missing flag,
// a file that does not exist, an unwritable output directory); 2 an internal
// error.
import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { crc32, deflateRawSync } from "node:zlib";

// The repository root, found from this file's own path, so the script works
// from any working directory.
const REPO_ROOT = dirname(dirname(fileURLToPath(import.meta.url)));

const FLAGS = ["--exe", "--readme", "--out", "--version", "--platform"];

const USAGE = `Usage:
  node scripts/package-release.mjs --exe <path> --readme <path> --out <dir> --version <string> --platform <string>

Flags:
  --exe <path>        the program
  --readme <path>     the README source; it goes into the zip as README.md
  --out <dir>         the output directory; it is created if it is missing
  --version <string>  the version; it is part of the zip's name
  --platform <string> the platform; it is part of the zip's name, and it starts
                      with windows, linux or macos

Writes <out>/lumingo-<version>-<platform>.zip.
`;

// 1980-01-01 00:00:00, the oldest timestamp a zip entry can carry. A fixed
// timestamp is what makes the archive deterministic.
const DOS_DATE = 0x0021;
const DOS_TIME = 0x0000;

/** An error the caller caused: a missing flag, a missing file, a bad directory. */
class InputError extends Error {}

function fail(message) {
  throw new InputError(message);
}

/**
 * The command line. Every flag is required, there are no others, and --help
 * is the only exception.
 */
function parseArgs(argv) {
  if (argv.includes("--help")) return { help: true };

  const options = {};
  for (let i = 0; i < argv.length; i += 1) {
    const flag = argv[i];
    if (!flag.startsWith("--")) fail(`unexpected argument: ${flag}`);
    if (!FLAGS.includes(flag)) fail(`unknown flag: ${flag}`);
    if (options[flag] !== undefined) fail(`${flag} was given twice`);
    const value = argv[i + 1];
    if (value === undefined || value.startsWith("--")) fail(`${flag} needs a value`);
    options[flag] = value;
    i += 1;
  }
  for (const flag of FLAGS) {
    if (options[flag] === undefined) fail(`missing flag: ${flag}`);
  }
  return options;
}

/** A file's bytes, or an input error when it is not there. */
function readSource(path, what) {
  let stats;
  try {
    stats = statSync(path);
  } catch {
    fail(`${what} does not exist: ${path}`);
  }
  if (!stats.isFile()) fail(`${what} is not a regular file: ${path}`);
  try {
    return readFileSync(path);
  } catch {
    fail(`${what} cannot be read: ${path}`);
  }
}

/**
 * The archive. Every entry is written as a local header, the data, and a
 * central directory entry; the directory is closed by an end-of-directory
 * record. Entries are deflated when that is smaller and stored when it is
 * not; both are methods Windows Explorer reads.
 */
function buildZip(entries) {
  const parts = [];
  const directory = [];
  let offset = 0;

  for (const entry of entries) {
    const name = Buffer.from(entry.name, "utf8");
    const deflated = deflateRawSync(entry.data);
    const stored = deflated.length >= entry.data.length;
    const body = stored ? entry.data : deflated;
    const method = stored ? 0 : 8;
    const checksum = crc32(entry.data) >>> 0;

    const local = Buffer.alloc(30);
    local.writeUInt32LE(0x04034b50, 0); // local file header signature
    local.writeUInt16LE(20, 4); // version needed to extract
    local.writeUInt16LE(0, 6); // general purpose flags
    local.writeUInt16LE(method, 8);
    local.writeUInt16LE(DOS_TIME, 10);
    local.writeUInt16LE(DOS_DATE, 12);
    local.writeUInt32LE(checksum, 14);
    local.writeUInt32LE(body.length, 18); // compressed size
    local.writeUInt32LE(entry.data.length, 22); // uncompressed size
    local.writeUInt16LE(name.length, 26);
    local.writeUInt16LE(0, 28); // extra field length
    parts.push(local, name, body);

    const central = Buffer.alloc(46);
    central.writeUInt32LE(0x02014b50, 0); // central file header signature
    central.writeUInt16LE((3 << 8) | 20, 4); // version made by: Unix, so the mode below counts
    central.writeUInt16LE(20, 6); // version needed to extract
    central.writeUInt16LE(0, 8); // general purpose flags
    central.writeUInt16LE(method, 10);
    central.writeUInt16LE(DOS_TIME, 12);
    central.writeUInt16LE(DOS_DATE, 14);
    central.writeUInt32LE(checksum, 16);
    central.writeUInt32LE(body.length, 20);
    central.writeUInt32LE(entry.data.length, 24);
    central.writeUInt16LE(name.length, 28);
    central.writeUInt16LE(0, 30); // extra field length
    central.writeUInt16LE(0, 32); // comment length
    central.writeUInt16LE(0, 34); // disk number start
    central.writeUInt16LE(0, 36); // internal file attributes
    central.writeUInt32LE(((entry.run ? 0o100755 : 0o100644) << 16) >>> 0, 38); // file mode
    central.writeUInt32LE(offset, 42); // offset of the local header
    directory.push(central, name);

    offset += local.length + name.length + body.length;
  }

  const start = offset;
  const centralDirectory = Buffer.concat(directory);

  const end = Buffer.alloc(22);
  end.writeUInt32LE(0x06054b50, 0); // end of central directory signature
  end.writeUInt16LE(0, 4); // number of this disk
  end.writeUInt16LE(0, 6); // disk with the central directory
  end.writeUInt16LE(entries.length, 8); // entries on this disk
  end.writeUInt16LE(entries.length, 10); // entries in total
  end.writeUInt32LE(centralDirectory.length, 12);
  end.writeUInt32LE(start, 16);
  end.writeUInt16LE(0, 20); // comment length

  return Buffer.concat([...parts, centralDirectory, end]);
}

/**
 * What is in the zip, as it lies there on Windows. The document check and the
 * licence register read this list, so it holds plain names.
 */
function collectMembers(options) {
  const members = [
    { name: ".env.example", from: ".env.example" },
    { name: "LICENSE", from: "LICENSE" },
    { name: "LICENSE-CONTENT", from: "LICENSE-CONTENT" },
    { name: "NOTICE", from: "NOTICE" },
    { name: "README.md", from: resolve(options["--readme"]) },
    { name: "curriculum/catalogs", from: "curriculum/catalogs" },
    { name: "curriculum/units", from: "curriculum/units" },
    { name: "lumingo.exe", from: resolve(options["--exe"]), run: true },
    { name: "models/manifest.toml", from: "models/manifest.toml" },
  ];
  const files = members.flatMap(({ name, from, run }) => {
    const path = resolve(REPO_ROOT, from);
    if (!statSync(path, { throwIfNoEntry: false })?.isDirectory()) return [{ name, data: readSource(path, name), run }];
    const inside = filesIn(path);
    if (inside.length === 0) fail(`${name} is empty`);
    return inside.map((file) => ({ name: `${name}/${file}`, data: readSource(join(path, file), name) }));
  });

  const platform = options["--platform"];
  if (platform.startsWith("windows")) return files;
  if (platform.startsWith("linux")) return files.map((file) => (file.run ? { ...file, name: "lumingo" } : file));
  if (platform.startsWith("macos")) return macApp(files, options);
  return fail(`--platform has to start with windows, linux or macos: ${platform}`);
}

/** The files under a folder, as paths with `/`. */
function filesIn(dir) {
  return readdirSync(dir, { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isFile() && entry.name !== ".gitkeep")
    .map((entry) => join(entry.parentPath, entry.name).slice(dir.length + 1).replaceAll("\\", "/"));
}

/** The same files as a macOS app, with the README next to it. */
function macApp(files, options) {
  const place = (file) => {
    if (file.run) return "Lumingo.app/Contents/MacOS/lumingo";
    return file.name === "README.md" ? file.name : `Lumingo.app/Contents/Resources/${file.name}`;
  };
  // An app opened from the Finder never reads a file next to itself.
  const app = files.filter((file) => file.name !== ".env.example").map((file) => ({ ...file, name: place(file) }));
  const desktop = join(REPO_ROOT, "apps/desktop");
  // macOS wants plain numbers there. The zip's name has the whole version.
  const version = options["--version"].match(/^\d+(\.\d+){0,2}/)?.[0] ?? "0.0.0";
  const plist = readSource(join(desktop, "Info.plist"), "Info.plist").toString().replaceAll("@VERSION@", version);
  app.push({ name: "Lumingo.app/Contents/Info.plist", data: Buffer.from(plist) });
  app.push({ name: "Lumingo.app/Contents/Resources/icon.icns", data: readSource(join(desktop, "icon.icns"), "the icon") });
  if (process.platform !== "darwin") {
    process.stderr.write("warning: not on a Mac, so the app is not signed and an Apple chip will refuse it\n");
    return app;
  }

  const stage = join(resolve(options["--out"]), "stage");
  rmSync(stage, { recursive: true, force: true });
  for (const { name, data, run } of app) {
    mkdirSync(dirname(join(stage, name)), { recursive: true });
    writeFileSync(join(stage, name), data, { mode: run ? 0o755 : 0o644 });
  }
  execFileSync("codesign", ["--force", "--sign", "-", join(stage, "Lumingo.app")], { stdio: "inherit" });
  const signed = filesIn(stage).map((name) => ({
    name,
    data: readFileSync(join(stage, name)),
    run: name.startsWith("Lumingo.app/Contents/MacOS/"),
  }));
  rmSync(stage, { recursive: true });
  return signed;
}

function run(argv) {
  const options = parseArgs(argv);
  if (options.help) {
    process.stdout.write(USAGE);
    return 0;
  }

  const version = options["--version"];
  const platform = options["--platform"];
  const namePart = /^[A-Za-z0-9][A-Za-z0-9._+-]*$/;
  if (!namePart.test(version)) fail(`--version is not a usable name part: ${version}`);
  if (!namePart.test(platform)) fail(`--platform is not a usable name part: ${platform}`);

  const outDir = resolve(options["--out"]);
  const zipPath = join(outDir, `lumingo-${version}-${platform}.zip`);

  const members = collectMembers(options).sort((a, b) => Buffer.compare(Buffer.from(a.name), Buffer.from(b.name)));
  const zip = buildZip(members);

  try {
    mkdirSync(outDir, { recursive: true });
    writeFileSync(zipPath, zip);
  } catch {
    fail(`the output directory cannot be written: ${outDir}`);
  }

  const report = [
    `zip: ${zipPath}`,
    `size: ${zip.length} bytes`,
    ...members.map((member) => `${member.name}: ${member.data.length} bytes`),
  ];
  process.stdout.write(`${report.join("\n")}\n`);
  return 0;
}

try {
  process.exitCode = run(process.argv.slice(2));
} catch (error) {
  if (error instanceof InputError) {
    process.stderr.write(`error: ${error.message}\n`);
    process.exitCode = 1;
  } else {
    process.stderr.write(`internal error: ${error?.stack ?? error}\n`);
    process.exitCode = 2;
  }
}
