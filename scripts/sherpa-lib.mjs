// Makes the sherpa-onnx library folder that the builds with real voices link.
//
// The static archive sherpa-onnx publishes also holds espeak-ng, its `ucd`
// part (both GPL-3.0) and piper_phonemize, which calls espeak-ng. Linking them
// would put the app under the GPL. The rest of the library calls exactly two
// functions of theirs, and only for voices that are read through espeak-ng
// (Piper, Matcha, Kokoro, Kitten). The app offers none of those, so this
// script leaves the three libraries out and puts its own stand-ins in their
// place: starting such a voice then fails, and everything else is unchanged.
//
// The archive is pinned by its SHA-256. The folder is `target/sherpa-onnx`
// unless --out names another one; `.cargo/config.toml` points the build there.
//
// `--check <file>` looks for espeak-ng inside a finished program.
//
// Exit codes: 0 the folder is ready, or the program is clean; 1 a wrong
// checksum, a failed step, or espeak-ng found; 2 a usage error.
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, readdirSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const ROOT = dirname(dirname(fileURLToPath(import.meta.url)));

// The version of the `sherpa-onnx` crate in crates/speech/Cargo.toml.
const VERSION = "1.13.8";

// The compiler adds the leading underscore of macOS itself.
const MAC_PHONEMIZE =
  "_ZN5piper16phonemize_eSpeakENSt3__112basic_stringIcNS0_11char_traitsIcEENS0_9allocatorIcEEEERNS_19eSpeakPhonemeConfigERNS0_6vectorINS9_IDiNS4_IDiEEEENS4_ISB_EEEE";

const TARGETS = {
  "x86_64-unknown-linux-gnu": {
    archive: `sherpa-onnx-v${VERSION}-linux-x64-static-lib`,
    sha256: "e1fdc5b67530e15741ef897fa5ffff297056f3bf0c6d829a27af9225a4c4b5a6",
    file: (name) => `lib${name}.a`,
    phonemize: "_ZN5piper16phonemize_eSpeakESsRNS_19eSpeakPhonemeConfigERSt6vectorIS2_IDiSaIDiEESaIS4_EE",
  },
  "aarch64-apple-darwin": {
    archive: `sherpa-onnx-v${VERSION}-osx-arm64-static-lib`,
    sha256: "9091bf160dc7fdacedbc906b212badf53c2993f4e5277a0e03998e96c31d60da",
    file: (name) => `lib${name}.a`,
    phonemize: MAC_PHONEMIZE,
  },
  "x86_64-apple-darwin": {
    archive: `sherpa-onnx-v${VERSION}-osx-x64-static-lib`,
    sha256: "a3f88da3e54c850a12d61431e73f8affcd1f13738b75b768847dd79541835b4b",
    file: (name) => `lib${name}.a`,
    phonemize: MAC_PHONEMIZE,
  },
  "x86_64-pc-windows-msvc": {
    archive: `sherpa-onnx-v${VERSION}-win-x64-static-MT-Release-lib`,
    sha256: "56ffcf3c454c1f14f7bc9887286cc8143e7e542dc632804e1c447d5f8d534eaf",
    file: (name) => `${name}.lib`,
    phonemize:
      "?phonemize_eSpeak@piper@@YAXV?$basic_string@DU?$char_traits@D@std@@V?$allocator@D@2@@std@@AEAUeSpeakPhonemeConfig@1@AEAV?$vector@V?$vector@_UV?$allocator@_U@std@@@std@@V?$allocator@V?$vector@_UV?$allocator@_U@std@@@std@@@2@@3@@Z",
  },
};

/**
 * What is left in the archive and ends up in the program, for the licence
 * register and the NOTICE. Read from the `cmake/` folder of the sherpa-onnx
 * release and from the licence file of each project. When VERSION changes,
 * read them again.
 */
export const CONTENTS = [
  { name: "Eigen", licence: "MPL-2.0" },
  { name: "hclust-cpp", licence: "BSD-2-Clause" },
  { name: "kaldi-decoder", licence: "Apache-2.0" },
  { name: "kaldi-native-fbank", licence: "Apache-2.0" },
  { name: "kaldifst", licence: "Apache-2.0" },
  { name: "KISS FFT", licence: "BSD-3-Clause" },
  { name: "nlohmann/json", licence: "MIT" },
  { name: "ONNX Runtime", licence: "MIT" },
  { name: "OpenFst", licence: "Apache-2.0" },
  { name: "sherpa-onnx", licence: "Apache-2.0" },
  { name: "simple-sentencepiece", licence: "Apache-2.0" },
];

// Texts inside espeak-ng that stand in every program that links it, and
// nowhere else in the archive.
const TRACES = ["Wrong version of espeak-ng-data", "Full dictionary is not installed for"];

const DROPPED = ["espeak-ng", "piper_phonemize", "ucd"];

/** The stand-ins, in Rust because the build has a Rust compiler anyway. */
function standIns(target) {
  return {
    // sherpa-onnx calls this first and wants a sample rate back. Anything
    // else makes it say so and stop.
    "espeak-ng": `
      #[unsafe(no_mangle)]
      pub extern "C" fn espeak_Initialize(_: i32, _: i32, _: *const u8, _: i32) -> i32 { -1 }`,
    // Never reached, because the call above has failed before it.
    piper_phonemize: `
      unsafe extern "C" { safe fn abort() -> !; }
      #[unsafe(export_name = "${target.phonemize}")]
      pub extern "C" fn phonemize(_: *mut u8, _: *mut u8, _: *mut u8) { abort() }`,
    // Only espeak-ng itself uses it, but the linker wants the file.
    ucd: `
      #[unsafe(no_mangle)]
      pub static LUMINGO_NO_UCD: u8 = 0;`,
  };
}

/** A static library with one object in it. rustc writes the symbol table. */
function archiveOf(name, object) {
  const field = (text, width) => String(text).padEnd(width);
  const header = `${field(`${name}/`, 16)}${field(0, 12)}${field(0, 6)}${field(0, 6)}${field(644, 8)}${field(object.length, 10)}\`\n`;
  return Buffer.concat([Buffer.from(`!<arch>\n${header}`), object, Buffer.from(object.length % 2 ? "\n" : "")]);
}

async function make(triple, out) {
  const target = TARGETS[triple];
  const stamp = join(out, "stamp");
  const recipe = createHash("sha256").update(readFileSync(fileURLToPath(import.meta.url))).update(triple).digest("hex");
  if (existsSync(stamp) && readFileSync(stamp, "utf8") === recipe) {
    console.log(`${out} is up to date`);
    return;
  }

  const url = `https://github.com/k2-fsa/sherpa-onnx/releases/download/v${VERSION}/${target.archive}.tar.bz2`;
  console.log(`fetching ${url}`);
  const response = await fetch(url);
  if (!response.ok) throw new Error(`the download answered ${response.status}`);
  const bytes = Buffer.from(await response.arrayBuffer());
  const got = createHash("sha256").update(bytes).digest("hex");
  if (got !== target.sha256) throw new Error(`the archive has checksum ${got}, expected ${target.sha256}`);

  // Built next to the folder and moved into place, so a stopped run leaves
  // nothing that looks finished.
  const part = `${out}.part`;
  rmSync(part, { recursive: true, force: true });
  mkdirSync(part, { recursive: true });
  // Names without a drive letter: some versions of tar read "D:" as a host.
  writeFileSync(join(part, "archive.tar.bz2"), bytes);
  execFileSync("tar", ["-xjf", "archive.tar.bz2", "--strip-components=2"], { cwd: part, stdio: "inherit" });
  rmSync(join(part, "archive.tar.bz2"));

  for (const [name, code] of Object.entries(standIns(target))) {
    const library = join(part, target.file(name));
    if (!existsSync(library)) throw new Error(`the archive has no ${target.file(name)}`);
    execFileSync(
      "rustc",
      ["-", "--crate-name", `no_${name.replace("-", "_")}`, "--crate-type=lib", "--edition=2024", "--emit=obj", "-Cpanic=abort", "-Copt-level=2", `--target=${triple}`, "-o", "stand-in.o"],
      { cwd: part, input: `#![no_std]${code}`, stdio: ["pipe", "inherit", "inherit"] },
    );
    writeFileSync(library, archiveOf("stand-in.o", readFileSync(join(part, "stand-in.o"))));
  }
  rmSync(join(part, "stand-in.o"));

  for (const name of readdirSync(part)) check(join(part, name));
  writeFileSync(join(part, "stamp"), recipe);
  rmSync(out, { recursive: true, force: true });
  renameSync(part, out);
  console.log(`${out} is ready, without ${DROPPED.join(", ")}`);
}

function check(path) {
  const bytes = readFileSync(path);
  const found = TRACES.filter((trace) => bytes.includes(trace));
  if (found.length > 0) throw new Error(`${path} contains espeak-ng: "${found[0]}"`);
}

const HOSTS = {
  darwin: process.arch === "arm64" ? "aarch64-apple-darwin" : "x86_64-apple-darwin",
  linux: "x86_64-unknown-linux-gnu",
  win32: "x86_64-pc-windows-msvc",
};

async function main(args) {
  const options = {};
  for (let i = 0; i < args.length; i += 2) {
    if (!["--target", "--out", "--check"].includes(args[i]) || args[i + 1] === undefined) {
      console.error("usage: node scripts/sherpa-lib.mjs [--target <triple>] [--out <dir>] | --check <program>");
      process.exit(2);
    }
    options[args[i]] = args[i + 1];
  }
  const triple = options["--target"] ?? HOSTS[process.platform];
  if (!TARGETS[triple]) {
    console.error(`no library for ${triple}; known: ${Object.keys(TARGETS).join(", ")}`);
    process.exit(2);
  }

  try {
    if (options["--check"]) {
      check(options["--check"]);
      console.log(`${options["--check"]} holds no espeak-ng`);
    } else {
      await make(triple, resolve(options["--out"] ?? join(ROOT, "target/sherpa-onnx")));
    }
  } catch (error) {
    console.error(error.message);
    process.exit(1);
  }
}

// gen-notices.mjs imports the list above; that must not start a download.
if (process.argv[1] !== undefined && pathToFileURL(resolve(process.argv[1])).href === import.meta.url) {
  await main(process.argv.slice(2));
}
