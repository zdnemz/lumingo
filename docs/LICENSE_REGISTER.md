# License register

Nothing third-party enters the build, the release zip, the repository, or a
first-run download without a row here. This file records what each item's
license states and how the project uses it. It is not legal advice. For
anything marked `review`, read the full license text before use.

## 1. Project licenses

| Part | License | File |
|---|---|---|
| Source code | Apache-2.0 | `LICENSE` |
| Curriculum content written for this project | CC BY-SA 4.0 | `LICENSE-CONTENT` |
| Artwork drawn for this project (Lumi, icons, favicon) | Apache-2.0 | `LICENSE` |
| Third-party data in `curriculum/data/` | Each under its own terms | A license file next to each data set |
| Speech models | Each under its own terms. Downloaded by the user's machine from the upstream host. Not part of the repository or the release zip. | `models/manifest.toml` |

## 2. Rules

1. **Status values.** `ok`: license known and compatible, checked on the date shown. In the prose sections 3 to 7 that check is a human one: someone read the license text at the source, against the package that was actually downloaded. In the machine table of section 10 the check is a machine one, and it means exactly this: the license is the one the package's own metadata states, and it is on the allow list that `cargo deny` and `check-licenses.mjs` enforce, as of the date shown. `verify`: believed compatible, must be checked at the source before use. `review`: usable only under the conditions in the notes. `blocked`: must not be used.
2. **Code.** Allowed without discussion: MIT, Apache-2.0, BSD-2-Clause, BSD-3-Clause, ISC, Zlib, Unlicense, CC0-1.0, BSL-1.0, Unicode licenses. A row with status `review` is needed first for MPL-2.0 and LGPL. Blocked: GPL, AGPL, SSPL, and any license with a non-commercial or field-of-use limit on code.
3. **Models.** A model may carry use restrictions (for example OpenRAIL-M) if the project does not redistribute it, the app shows the license before download, and the restrictions do not conflict with normal use of a language tutor. Non-commercial model licenses are blocked.
4. **Content sources.** Authored content is original. Third-party text may enter authored files only if its license is compatible with CC BY-SA 4.0. Otherwise it stays in its own file under its own terms and is used as data.
5. **Evaluation data.** Datasets used only to measure are downloaded by script, never committed, and never shipped.
6. **Tooling.** `cargo deny check licenses` (configured in `deny.toml`) runs in CI. Its allowlist mirrors rule 2.
7. **Attribution.** `NOTICE` lists the attribution lines that the licenses below require.
8. **Notices.** Two licences need a notice of their own when an item under them is shipped: `MPL-2.0` and `CC-BY-4.0`. Every shipped item whose licence is one of those has a row in the attribution table of section 10, and `scripts/gen-notices.mjs` renders that row's notice under the item's own line in `NOTICE`.

## 3. Rust crates in the build

Licenses were read from the crate metadata of the versions in `Cargo.lock`, and
`cargo deny check licenses` passes. Checked 2026-10-05.

| Crate | Use | License | Status |
|---|---|---|---|
| axum | Scripted provider server in the `llm-client` and `app-core` tests | MIT | ok |
| gpui-kit 1.2.0 (with GPUI 0.3.0 and gpui-base 1.2.0) | Draws the window of `apps/desktop`: layout, text input, focus and accessibility. Its styled components are switched off. License read from the crate metadata. Checked 2026-12-28. | Apache-2.0 | ok |
| cbindgen 0.28.0, dwrote 0.11.5, option-ext 0.2.0 | Pulled in by GPUI. Of the three only option-ext is in a release, the Linux one; dwrote is in no build of this project, and cbindgen is a build tool. Unmodified crates.io dependencies. | MPL-2.0 | review: per-crate exceptions in `deny.toml`, waiting for the owner. Added 2026-12-28. |
| tokio, tokio-util | Async runtime and cancellation. `storage` also uses its file functions for the pre-upgrade backup. | MIT | ok |
| jsonschema | Checks unit files and catalogs against their JSON Schema in `crates/curriculum`. Default features are off, so it has no HTTP or file reference resolver and no TLS stack. Checked 2026-10-05, version 0.58.5. | MIT | ok |
| referencing, jsonschema-regex, jsonschema-value, fluent-uri, fancy-regex, email_address, uuid-simd, vsimd, outref, data-encoding, micromap, fraction, num-cmp, bytecount, ahash, strum, unicode-general-category | Dependencies of jsonschema. Checked 2026-10-05. | MIT, or MIT OR Apache-2.0, or Apache-2.0 (unicode-general-category) | ok |
| borrow-or-share | Dependency of fluent-uri, which jsonschema uses for references. Its LICENSE file is MIT No Attribution, which asks for less than MIT. It is allowed through a per-crate exception in `deny.toml`. Checked 2026-10-05, version 0.2.4. | MIT-0 | ok |
| serde, serde_json | Serialisation | MIT OR Apache-2.0 | ok |
| clap | Command-line options of `apps/desktop`, `tools/content-cli` and `tools/tutor-cli` | MIT OR Apache-2.0 | ok |
| anyhow, thiserror | Errors | MIT OR Apache-2.0 | ok |
| tracing, tracing-subscriber | Logging | MIT | ok |
| sha2, base64 | sha2 gives the SHA-256 checksum of each unit file in `crates/curriculum`, and the checksums of the downloaded model files in `crates/model-manager`. A development dependency of `crates/app-core`, for the model download tests. | MIT OR Apache-2.0 | ok |
| sqlx (sqlx-core, sqlx-sqlite) | SQLite access, connection pools and migrations in `crates/storage`. Runtime query functions only, no compile-time query macros. | MIT OR Apache-2.0 | ok |
| libsqlite3-sys 0.37.0 and the bundled SQLite 3.51.3 | Builds SQLite from source inside `crates/storage` so no system library is needed | MIT (the crate). The bundled SQLite source states "The author disclaims copyright to this source code", which is public domain. | ok |
| chrono | `Timestamp` and `LocalDate` in `crates/storage`, built without the clock and time-zone features | MIT OR Apache-2.0 | ok |
| tempfile | One temporary database file per test in `crates/storage` (dev only) | MIT OR Apache-2.0 | ok |
| foldhash, ICU crates (`icu_*`, `idna`, `url`) and other small transitive crates of sqlx | Hashing, URL parsing | Zlib, Unicode-3.0, MIT OR Apache-2.0 | ok |
| futures-util | Streams in `llm-client` | MIT OR Apache-2.0 | ok |
| async-trait | Async trait methods of `LlmClient` | MIT OR Apache-2.0 | ok |
| url | URL and host parsing for the allowlist | MIT OR Apache-2.0 | ok |
| reqwest | HTTP client for LLM calls in `llm-client`; built without default features, so no bundled TLS provider and no system proxy | MIT OR Apache-2.0 | ok |
| hyper, hyper-util, tokio-native-tls | Transport under reqwest | MIT | ok |
| hyper-tls | TLS connector under reqwest | MIT/Apache-2.0 | ok |
| native-tls | TLS backend choice: Schannel on Windows (no library to install), Security framework on macOS, OpenSSL on Linux | MIT OR Apache-2.0 | ok |
| schannel | Windows binding used by native-tls | MIT | ok |
| openssl, openssl-sys, openssl-probe | Linux binding used by native-tls. They link the system OpenSSL library and do not bundle it; building needs its headers | Apache-2.0, MIT, MIT OR Apache-2.0 | ok |
| toml (with toml_parser, toml_writer, toml_datetime, serde_spanned, winnow) | Reads and writes `providers.toml` in `llm-client`; reads the engines file (which model files the speech engines load) in `crates/app-core`, and the sherpa engines file of `tools/tutor-cli` (`sherpa` feature, off by default) | MIT OR Apache-2.0; winnow MIT | ok |
| tempfile (with fastrand) | Temporary directories in `llm-client` tests | MIT OR Apache-2.0 | ok |
| sysinfo | Installed memory in the hardware profile of `crates/app-core` (only the `system` feature; the same crate version as `tools/bench`). Checked 2026-10-05, version 0.36.1. | MIT | ok |
| iana-time-zone, iana-time-zone-haiku, android_system_properties | Pulled in by the `clock` feature of chrono, which `crates/app-core` uses to read the learner's local calendar day for streaks (unix targets only; Windows uses `windows-link`). Checked 2026-10-05. | MIT OR Apache-2.0 | ok |
| rtrb | Lock-free single-producer single-consumer ring buffer in `audio-io` (0.4.0). Its `unsafe` is inside the crate, audited by its authors; `audio-io` itself forbids unsafe. | MIT OR Apache-2.0 | ok |
| rubato 5.0.1 and its dependencies (audioadapter, audioadapter-buffers, audioadapter-sample, realfft, rustfft, windowfunctions, num-complex, num-integer, num-traits, primal-check, strength_reduce, transpose, visibility) | Sample-rate conversion to 16 kHz and to the playback device rate in `audio-io`. Licenses read from each crate's `Cargo.toml` in the registry source. | MIT OR Apache-2.0 for rubato; realfft and windowfunctions MIT; visibility Zlib OR MIT OR Apache-2.0; the rest MIT OR Apache-2.0 | ok |
| audio-codec-algorithms 0.8.1 | Sample-format conversion pulled in by audioadapter-sample | 0BSD OR Apache-2.0 (used under Apache-2.0) | ok |
| cpal 0.18.2 and its platform dependencies (windows, windows-core and siblings, alsa, alsa-sys, coreaudio-rs, objc2 family, jni, ndk, wasm-bindgen family, dasp_sample, and others) | Audio capture and playback in `audio-io`, behind the off-by-default `cpal-backend` feature. Licenses read from `cargo metadata --all-features` on 2026-10-05, every platform's dependencies included. UNVERIFIED on hardware. | cpal Apache-2.0; dependencies MIT, Apache-2.0, Zlib or BSD choices (all offer MIT or Apache-2.0) | ok |
| toml | Reads the phone map and the calibration file in `pron-engine` | MIT OR Apache-2.0 | ok |
| hound | Reads WAV files in the `pron` program (`ort-backend` feature, off by default) | Apache-2.0 | ok |
| ort, ort-sys 2.0.0-rc.13 | ONNX Runtime bindings for the phoneme model (`ort-backend` feature, off by default). Built with `load-dynamic`, so no runtime is downloaded or linked at build time. | MIT OR Apache-2.0 | ok. Read from the crate metadata and the `LICENSE-MIT` and `LICENSE-APACHE` files in the published package. The ONNX Runtime library the program loads is a separate item (section 6). |
| libloading | Loads the ONNX Runtime library (dependency of `ort`) | ISC | ok |
| ndarray, matrixmultiply, rawpointer, num-complex, num-integer, num-traits | Dependencies of `ort` | MIT OR Apache-2.0 | ok |
| webpki-roots | CA root data, pulled in only by the build script of `sherpa-onnx-sys` when the optional `sherpa` feature of `speech` is on. Not in the default build. | CDLA-Permissive-2.0 | review: per-crate exception in `deny.toml` for this reason only |

## 4. JavaScript packages

None is shipped. The two below are development tooling at the repository root.

| Package | Use | License | Status | Notes |
|---|---|---|---|---|
| husky, lint-staged | Git hooks: lint-staged formats the staged Rust files, then `scripts/verify.sh` runs the checks of `.github/workflows/ci.yml` before a commit is made. | MIT | ok | Checked 2026-10-09. Pinned in the root `package.json`. |

## 5. Fonts

Embedded in the program from `apps/desktop/fonts/`. Nothing is loaded from a
font service. The OFL text is next to the font files and at the end of
`NOTICE`, which travels in the release zip.

| Font | Use | License | Status | Notes |
|---|---|---|---|---|
| Atkinson Hyperlegible Next | All text | OFL-1.1 | ok | Four weights, unmodified. No Reserved Font Name is stated in the license text. Checked 2026-12-28. |

## 6. Planned, not yet in the build

These rows are carried over from the project plan. A row says `ok` with a date
once it is used and its license was read at the source. Every other row stays
`verify` until someone does that.

| Item | Planned use | Expected license | Status |
|---|---|---|---|
| sherpa-onnx 1.13.8 (Rust crate and native library) | VAD, STT, TTS runtime, the `sherpa` feature of `speech`, part of the `voice` build of the app | Apache-2.0 | ok since 2026-12-29, under one condition: the library is made by `scripts/sherpa-lib.mjs`. The archive upstream publishes also holds espeak-ng and `ucd` (GPL-3.0, section 7) and `piper_phonemize`, which calls espeak-ng. The rest of the archive calls two functions of theirs, `espeak_Initialize` and `piper::phonemize_eSpeak`, both only for voices of the Piper, Matcha, Kokoro and Kitten kind. The script puts stand-ins in the place of the three libraries, and the app offers none of those voices. One object file upstream (`piper-phonemize-lexicon`) was compiled with the header `speak_lib.h` of espeak-ng; it takes the declaration of one function and the value of one constant from it, and no code. The release build looks for espeak-ng in the finished program and stops when it finds it. The other parts of the archive are the `library` rows of section 10. |
| ONNX Runtime (the native library; the `ort` crate is in section 3) | Phoneme model inference. `pron-engine` loads it at run time from `ORT_DYLIB_PATH`; nothing in the repository bundles it. | MIT | verify |
| harper-core 0.68.0 (with harper-brill 0.68.0, harper-pos-utils 0.68.0, burn 0.18.0, ammonia 4.2.1, cssparser 0.38.0, dtoa-short 0.3.5, colored 3.1.1) | Rule-based grammar findings behind the `GrammarCheck` seam (assessment spec 5.3, X5; writing workshop first layer; warning W03). Licenses read from the `Cargo.toml` of each crate in the registry source on 2026-10-06 (0.54.0) and re-checked on 2026-10-10 (0.68.0): harper-core, harper-brill and harper-pos-utils say `Apache-2.0`, ammonia says `MIT OR Apache-2.0`, **cssparser, dtoa-short and colored say `MPL-2.0`**. harper-core needs ammonia (to clean markdown), ammonia needs cssparser, cssparser needs dtoa-short; colored is a dependency of the test/terminal paths of the harper stack. The package of harper-core holds no license file, and the upstream repository could not be reached to read one. The package also carries `dictionary.dict`, whose own terms the package does not state. **Version chosen empirically on 2026-10-10:** the pre-merge line linked 2.11.0, but that version (and 0.69+) cannot resolve in this tree — `harper-pos-utils` → `burn` → `tracel-llvm-bundler` → `liblzma-sys` links the native `lzma`, which conflicts with `sherpa-onnx-sys` → `zip` → `xz2` → `lzma-sys` (the pre-merge tree had no `speech/sherpa`, so the conflict never appeared there). 0.68.0 is the newest version that resolves next to sherpa (0.69 and 0.70 were tried and failed; 0.55..0.68 all resolve). It still pulls `burn` 0.18.0 (272 new lock entries) but no second native lzma link. `cargo deny check licenses` rejects exactly the three MPL-2.0 crates; the per-crate exceptions in `deny.toml` cover them. **A dependency of the workspace since 2026-10-10** (owner decision of that day, ADR-057): `assessment-engine`'s default-on `grammar` feature, linked into `tutor-engine` (X5, workshop layer one), `content-cli` (W03, spelling off) and `app-core` (one dictionary load in `Catalogs`). | Apache-2.0 for harper-core; MPL-2.0 for cssparser, dtoa-short and colored | ok (owner decision 2026-10-10). Weigh its build and memory cost in stage 7 measurements. |
| Silero VAD, Whisper base.en | The VAD and STT models a learner is offered | MIT, MIT | ok since 2026-12-29: both licence files read at the source. OpenAI's repository says the weights are MIT too; its Hugging Face card says Apache-2.0, which rule 2 also allows. |
| Whisper small.en, Moonshine (English), Parakeet | STT candidates | MIT, MIT, CC BY 4.0 | verify |
| Supertonic 3 | The voice a learner is offered | Model: OpenRAIL-M. Sample code, not used here: MIT. | ok since 2026-12-29 under rule 3, approved by the owner that day. The licence was read in full at the source. The project does not redistribute the model, the app shows paragraphs 5 and 6 and the whole of Attachment A before the download, and none of the 13 restrictions stops a language tutor. Two of them bind the app: users have to accept the restrictions (paragraph 5), which the download button asks, and generated speech has to be recognisable as machine made (Attachment A, e), which the voice page says. The LICENSE file beside the ONNX export is the MIT text of the sample code; the README there names OpenRAIL-M for the model. |
| wav2vec2 phoneme model, ZIPA | Phoneme model candidates | Apache-2.0, unknown | verify |
| CMUdict | Canonical pronunciations. `pron-engine` ships no dictionary: it reads a `cmudict.dict` file the user supplies. Crates.io was checked on 2026-10-05: `cmudict-fast` 0.8.0 and `mora-cmudict` 0.0.1 carry a copy of the data with its terms in `LICENSE-CMUDICT` (copyright 1993-2015 Carnegie Mellon University, redistribution allowed if the notice is kept), but the data is not covered by the crates' own `MIT OR Apache-2.0` metadata and the original source could not be reached to compare, so neither is a dependency. Shipping the data would need a `NOTICE` line. | BSD-style | verify |
| CEFR-J vocabulary profile | Checking word levels | Free with citation, not an open license | review |
| Octanove vocabulary profile C1/C2 | Word levels above B2 | CC BY-SA 4.0 | verify |
| speechocean762 | Evaluation only | CC BY 4.0 | verify |

## 7. Excluded on purpose

| Item | Reason |
|---|---|
| espeak-ng, piper1-gpl, and the voices that need them (Piper, Matcha, Kokoro, Kitten) | GPL-3.0. Linking espeak-ng would force the app's distribution under GPL. sherpa-onnx is linked without it (section 6). |
| Moonshine models for languages other than English | Non-commercial license. |
| L2-ARCTIC | Non-commercial. |
| CEFR and CEFR Companion Volume descriptor text | Council of Europe copyright. Scale names and citations only. |
| English Vocabulary Profile, English Grammar Profile, Oxford 3000 and 5000, textbook or exam text | Not openly licensed. |
| llama.cpp and any local language model | Out of scope for the product. |
| LanguageTool | Needs a Java runtime. Too heavy for the target machine. |

## 8. How to add an item

1. Find the license at the source: the license file in the package, the model card, or the publisher's terms page. A registry's metadata is a hint, not proof.
2. Add a row with a status and today's date.
3. If the status is `review` or `blocked`, stop and ask the owner.
4. If the item is a model, put its license and license URL in `models/manifest.toml` too.
5. If the license needs attribution, add the line to `NOTICE`.
6. A new row in the machine table of section 10 is not written by hand: run `scripts/gen-notices.mjs --print` to get the rows the build now has, read the license of each new item at the source, and keep the row's status `ok` only when the license is known and compatible. An item whose license is not known yet gets no `ok` row — it goes to the owner first, as step 3 says.

## 9. Promotional video

The promo video in `docs/` is built from this project's own interface and art,
with one third-party element: the voiceover and sound effects.

| Item | Use | License | Status | Notes |
|---|---|---|---|---|
| ElevenLabs-generated audio (short cut: voiceover, 5 lines, 6 effects. Long cut: voiceover, 10 lines, 6 effects) | Narration and sound effects in `docs/lumingo-promo.mp4`, `docs/lumingo-promo.webp` and `docs/lumingo-promo-long.mp4` | ElevenLabs terms of use; generated on the **Free** plan | review | Read at `https://elevenlabs.io/docs/help-center/legal/can-i-publish-the-content-i-generate-on-the-platform` on 2026-10-10 and re-checked 2026-10-11. The Free plan carries **no commercial licence** and requires attribution: published content must credit `elevenlabs.io`. The videos promote an Apache-2.0 project and are not sold, so the non-commercial limit is not breached, and the attribution requirement is met by the credit line under the embed in `README.md`. **If the project ever needs commercial use of this audio, or the credit line is removed, this row becomes blocking** — a paid plan grants the commercial licence and drops the attribution requirement. The audio is not part of the application, the release zip, or any first-run download; it exists only in the three committed video files. |

Both cuts are built from the same source. The long cut's captions use
word-level timings from the same alignment endpoint as the short cut's, and both
are built by the gitignored `.video/` project described below.

Both cuts show the web interface that was removed on 2026-12-28. They read their
text and fonts from its folder, so they can be rebuilt only from a commit made
before that date. Those fonts (Press Start 2P, Pixelify Sans and Noto Sans Mono)
are under OFL-1.1.

The Remotion tooling that builds it lives in a gitignored `.video/` folder and is
**not** a dependency of this project: no Remotion package enters the build, the
release, or the repository. Remotion's licence (free for individuals and
companies of up to three people) therefore does not apply to this repository's
distribution, and no row is needed for it.

This section is not the last one any more: section 10 came after it. The rule
is the same as it was. Adding a section in the middle shifted every section
after it, and five cross-references in the repository point at sections by
number — `crates/speech/README.md`, `deny.toml`, `models/manifest.toml` and two
rows above all broke silently. New sections go at the end, or the references
need updating in the same commit.

## 10. The shipped set

The shipped set is what the three release zips carry between them: the builds
for Windows x64, macOS (both chips) and Linux x64, with the `voice` feature. One
list serves all three, so a zip also names crates that only another one holds.
It is not the whole of `Cargo.lock` —
the lock file and `cargo metadata`'s resolve graph carry roughly two hundred
further crates that this build never activates (the off-by-default `ort` stack
and the dev-dependencies), and those
keep their rows in the earlier sections with their own statuses:
`webpki-roots` stays `review`, section 6's `verify` rows stay `verify`, and every
`review` row stays `review`. Two of them are repo assets rather than build
items — the promo video's audio in section 9 and the CEFR-J vocabulary profile
in section 6 — and neither gets a row here. Section 3's sentence about reading
the licenses from the crate metadata of the versions in `Cargo.lock` stays
true, and this section does not contradict it: this section says which of those
crates the release build links. The workspace's own crates are the project itself and get no row; the
project's licence is stated in section 1. The set is derived four ways: the
crates by
`cargo tree -p lumingo-desktop --features voice --edges normal,build --prefix none --format "{p} {l}"`
with a `--target` for each of the four builds. Cargo resolves build dependencies
for the host, so the generator also reads the Windows and Unix variants of
the resource compiler and speech archive tools from Cargo's all-target tree.
The remaining entries come from the font licence texts in
`apps/desktop/fonts/`, the `models/manifest.toml` file and the `members` array
in `scripts/package-release.mjs`. The targets are pinned in
`scripts/gen-notices.mjs`, so the set is the same on every machine.
Today that is 684 third-party crates, 11 native libraries, 1 font family, 3
downloadable models and 9 release members: 708 components in all, every one of them listed
in the `NOTICE`. The check proves that this table agrees with the build
(NFR-L1). It does **not** check licence compatibility: that is
`cargo deny check licenses`, which is already in the gate.

The table has one row per shipped item, sorted by kind and then by item. The
columns are `Item`, `Kind`, `Licence` and `Status`. `Kind` is one of `crate`,
`library`, `font`, `model` or `release`. A `library` is native code inside the
speech library; its licence comes from the list in `scripts/sherpa-lib.mjs`,
which was read at the source, because no package metadata states it. `Status` is `ok`, the only value the
check accepts for a shipped item, and rule 1 says what `ok` means for this
table: the licence is the one the package's own metadata states, and it is on
the allow list that `cargo deny` enforces, as of the date shown. A dependency
that enters the build gets one new row, and a dependency that leaves gets its
row deleted. A row's licence is the licence the source states, not a paraphrase
of it.

The rows are not written by hand. `scripts/gen-notices.mjs` writes them, and
`scripts/check-license-register.mjs` checks them.

Checked 2026-12-29.

| Item | Kind | Licence | Status |
|---|---|---|---|
| accesskit | crate | MIT OR Apache-2.0 | ok |
| accesskit_atspi_common | crate | MIT OR Apache-2.0 | ok |
| accesskit_consumer | crate | MIT OR Apache-2.0 | ok |
| accesskit_macos | crate | MIT OR Apache-2.0 | ok |
| accesskit_unix | crate | MIT OR Apache-2.0 | ok |
| accesskit_windows | crate | MIT OR Apache-2.0 | ok |
| addr2line | crate | Apache-2.0 OR MIT | ok |
| adler2 | crate | 0BSD OR MIT OR Apache-2.0 | ok |
| aes | crate | MIT OR Apache-2.0 | ok |
| ahash | crate | MIT OR Apache-2.0 | ok |
| aho-corasick | crate | Unlicense OR MIT | ok |
| allocator-api2 | crate | MIT OR Apache-2.0 | ok |
| alsa | crate | Apache-2.0/MIT | ok |
| alsa-sys | crate | MIT | ok |
| ammonia | crate | MIT OR Apache-2.0 | ok |
| anstream | crate | MIT OR Apache-2.0 | ok |
| anstyle | crate | MIT OR Apache-2.0 | ok |
| anstyle-parse | crate | MIT OR Apache-2.0 | ok |
| anstyle-query | crate | MIT OR Apache-2.0 | ok |
| anstyle-wincon | crate | MIT OR Apache-2.0 | ok |
| anyhow | crate | MIT OR Apache-2.0 | ok |
| arrayref | crate | BSD-2-Clause | ok |
| arrayvec | crate | MIT OR Apache-2.0 | ok |
| as-raw-xcb-connection | crate | MIT OR Apache-2.0 | ok |
| ash | crate | MIT OR Apache-2.0 | ok |
| ashpd | crate | MIT | ok |
| async-broadcast | crate | MIT OR Apache-2.0 | ok |
| async-channel | crate | Apache-2.0 OR MIT | ok |
| async-executor | crate | Apache-2.0 OR MIT | ok |
| async-fs | crate | Apache-2.0 OR MIT | ok |
| async-io | crate | Apache-2.0 OR MIT | ok |
| async-lock | crate | Apache-2.0 OR MIT | ok |
| async-net | crate | Apache-2.0 OR MIT | ok |
| async-process | crate | Apache-2.0 OR MIT | ok |
| async-recursion | crate | MIT OR Apache-2.0 | ok |
| async-signal | crate | Apache-2.0 OR MIT | ok |
| async-task | crate | Apache-2.0 OR MIT | ok |
| async-trait | crate | MIT OR Apache-2.0 | ok |
| atoi | crate | MIT | ok |
| atomic-waker | crate | Apache-2.0 OR MIT | ok |
| atomic_float | crate | Apache-2.0 OR MIT OR Unlicense | ok |
| atspi | crate | Apache-2.0 OR MIT | ok |
| atspi-common | crate | Apache-2.0 OR MIT | ok |
| atspi-proxies | crate | Apache-2.0 OR MIT | ok |
| audio-codec-algorithms | crate | 0BSD OR Apache-2.0 | ok |
| audioadapter | crate | MIT OR Apache-2.0 | ok |
| audioadapter-buffers | crate | MIT OR Apache-2.0 | ok |
| audioadapter-sample | crate | MIT OR Apache-2.0 | ok |
| autocfg | crate | Apache-2.0 OR MIT | ok |
| backtrace | crate | MIT OR Apache-2.0 | ok |
| base64 | crate | MIT OR Apache-2.0 | ok |
| bincode | crate | MIT | ok |
| bit-set | crate | Apache-2.0 OR MIT | ok |
| bit-vec | crate | Apache-2.0 OR MIT | ok |
| bit_field | crate | MIT OR Apache-2.0 | ok |
| bitflags | crate | MIT OR Apache-2.0 | ok |
| blanket | crate | MIT | ok |
| block-buffer | crate | MIT OR Apache-2.0 | ok |
| block-padding | crate | MIT OR Apache-2.0 | ok |
| block2 | crate | MIT | ok |
| blocking | crate | Apache-2.0 OR MIT | ok |
| borrow-or-share | crate | MIT-0 | ok |
| bumpalo | crate | MIT OR Apache-2.0 | ok |
| burn | crate | MIT OR Apache-2.0 | ok |
| burn-common | crate | MIT OR Apache-2.0 | ok |
| burn-core | crate | MIT OR Apache-2.0 | ok |
| burn-derive | crate | MIT OR Apache-2.0 | ok |
| burn-ir | crate | MIT OR Apache-2.0 | ok |
| burn-ndarray | crate | MIT OR Apache-2.0 | ok |
| burn-tensor | crate | MIT OR Apache-2.0 | ok |
| bytecount | crate | Apache-2.0/MIT | ok |
| bytemuck | crate | Zlib OR Apache-2.0 OR MIT | ok |
| bytemuck_derive | crate | Zlib OR Apache-2.0 OR MIT | ok |
| byteorder | crate | Unlicense OR MIT | ok |
| byteorder-lite | crate | Unlicense OR MIT | ok |
| bytes | crate | MIT | ok |
| bzip2 | crate | MIT/Apache-2.0 | ok |
| bzip2-sys | crate | MIT/Apache-2.0 | ok |
| cached | crate | MIT | ok |
| cached_proc_macro | crate | MIT | ok |
| cached_proc_macro_types | crate | MIT | ok |
| calloop | crate | MIT | ok |
| calloop-wayland-source | crate | MIT | ok |
| cbc | crate | MIT OR Apache-2.0 | ok |
| cc | crate | MIT OR Apache-2.0 | ok |
| cfg-if | crate | MIT OR Apache-2.0 | ok |
| cfg_aliases | crate | MIT | ok |
| chrono | crate | MIT OR Apache-2.0 | ok |
| cipher | crate | MIT OR Apache-2.0 | ok |
| clap | crate | MIT OR Apache-2.0 | ok |
| clap_builder | crate | MIT OR Apache-2.0 | ok |
| clap_derive | crate | MIT OR Apache-2.0 | ok |
| clap_lex | crate | MIT OR Apache-2.0 | ok |
| cmov | crate | Apache-2.0 OR MIT | ok |
| codespan-reporting | crate | Apache-2.0 | ok |
| color_quant | crate | MIT | ok |
| colorchoice | crate | MIT OR Apache-2.0 | ok |
| colored | crate | MPL-2.0 | ok |
| concurrent-queue | crate | Apache-2.0 OR MIT | ok |
| const-oid | crate | Apache-2.0 OR MIT | ok |
| const-random | crate | MIT OR Apache-2.0 | ok |
| const-random-macro | crate | MIT OR Apache-2.0 | ok |
| constant_time_eq | crate | CC0-1.0 OR MIT-0 OR Apache-2.0 | ok |
| convert_case | crate | MIT | ok |
| core-foundation | crate | MIT OR Apache-2.0 | ok |
| core-foundation-sys | crate | MIT OR Apache-2.0 | ok |
| core-graphics | crate | MIT OR Apache-2.0 | ok |
| core-graphics-types | crate | MIT OR Apache-2.0 | ok |
| core-text | crate | MIT OR Apache-2.0 | ok |
| core_maths | crate | MIT | ok |
| coreaudio-rs | crate | MIT/Apache-2.0 | ok |
| cosmic-text | crate | MIT OR Apache-2.0 | ok |
| cpal | crate | Apache-2.0 | ok |
| cpubits | crate | MIT OR Apache-2.0 | ok |
| cpufeatures | crate | MIT OR Apache-2.0 | ok |
| crc | crate | MIT OR Apache-2.0 | ok |
| crc-catalog | crate | MIT OR Apache-2.0 | ok |
| crc32fast | crate | MIT OR Apache-2.0 | ok |
| crossbeam-deque | crate | MIT OR Apache-2.0 | ok |
| crossbeam-epoch | crate | MIT OR Apache-2.0 | ok |
| crossbeam-queue | crate | MIT OR Apache-2.0 | ok |
| crossbeam-utils | crate | MIT OR Apache-2.0 | ok |
| crunchy | crate | MIT | ok |
| crypto-common | crate | MIT OR Apache-2.0 | ok |
| cssparser | crate | MPL-2.0 | ok |
| ctor | crate | Apache-2.0 OR MIT | ok |
| ctutils | crate | Apache-2.0 OR MIT | ok |
| cubecl-common | crate | MIT OR Apache-2.0 | ok |
| darling | crate | MIT | ok |
| darling_core | crate | MIT | ok |
| darling_macro | crate | MIT | ok |
| dasp_sample | crate | MIT OR Apache-2.0 | ok |
| data-encoding | crate | MIT | ok |
| data-url | crate | MIT OR Apache-2.0 | ok |
| deflate64 | crate | MIT | ok |
| deranged | crate | MIT OR Apache-2.0 | ok |
| derive-new | crate | MIT | ok |
| derive_more | crate | MIT | ok |
| derive_more-impl | crate | MIT | ok |
| digest | crate | MIT OR Apache-2.0 | ok |
| dirs | crate | MIT OR Apache-2.0 | ok |
| dirs-sys | crate | MIT OR Apache-2.0 | ok |
| dispatch2 | crate | Zlib OR Apache-2.0 OR MIT | ok |
| displaydoc | crate | MIT OR Apache-2.0 | ok |
| dlib | crate | MIT | ok |
| document-features | crate | MIT OR Apache-2.0 | ok |
| downcast-rs | crate | MIT/Apache-2.0 | ok |
| dtoa | crate | MIT OR Apache-2.0 | ok |
| dtoa-short | crate | MPL-2.0 | ok |
| dunce | crate | CC0-1.0 OR MIT-0 OR Apache-2.0 | ok |
| dyn-clone | crate | MIT OR Apache-2.0 | ok |
| either | crate | MIT OR Apache-2.0 | ok |
| email_address | crate | MIT | ok |
| embassy-futures | crate | MIT OR Apache-2.0 | ok |
| embed-resource | crate | MIT | ok |
| encoding_rs | crate | (Apache-2.0 OR MIT) AND BSD-3-Clause | ok |
| endi | crate | MIT | ok |
| enumflags2 | crate | MIT OR Apache-2.0 | ok |
| enumflags2_derive | crate | MIT OR Apache-2.0 | ok |
| enumn | crate | MIT OR Apache-2.0 | ok |
| equivalent | crate | Apache-2.0 OR MIT | ok |
| errno | crate | MIT OR Apache-2.0 | ok |
| etagere | crate | MIT/Apache-2.0 | ok |
| euclid | crate | MIT OR Apache-2.0 | ok |
| event-listener | crate | Apache-2.0 OR MIT | ok |
| event-listener-strategy | crate | Apache-2.0 OR MIT | ok |
| exr | crate | BSD-3-Clause | ok |
| fancy-regex | crate | MIT | ok |
| fastrand | crate | Apache-2.0 OR MIT | ok |
| fax | crate | MIT | ok |
| fdeflate | crate | MIT OR Apache-2.0 | ok |
| filedescriptor | crate | MIT | ok |
| filetime | crate | MIT/Apache-2.0 | ok |
| find-msvc-tools | crate | MIT OR Apache-2.0 | ok |
| flate2 | crate | MIT OR Apache-2.0 | ok |
| float-cmp | crate | MIT | ok |
| float-ord | crate | MIT / Apache-2.0 | ok |
| fluent-uri | crate | MIT | ok |
| flume | crate | Apache-2.0/MIT | ok |
| fnv | crate | Apache-2.0 / MIT | ok |
| foldhash | crate | Zlib | ok |
| font-types | crate | MIT OR Apache-2.0 | ok |
| fontconfig-parser | crate | MIT | ok |
| fontdb | crate | MIT | ok |
| foreign-types | crate | MIT/Apache-2.0 | ok |
| foreign-types-macros | crate | MIT/Apache-2.0 | ok |
| foreign-types-shared | crate | MIT/Apache-2.0 | ok |
| form_urlencoded | crate | MIT OR Apache-2.0 | ok |
| fraction | crate | MIT OR Apache-2.0 | ok |
| freetype-sys | crate | MIT | ok |
| fst | crate | Unlicense/MIT | ok |
| futf | crate | MIT / Apache-2.0 | ok |
| futures | crate | MIT OR Apache-2.0 | ok |
| futures-channel | crate | MIT OR Apache-2.0 | ok |
| futures-core | crate | MIT OR Apache-2.0 | ok |
| futures-executor | crate | MIT OR Apache-2.0 | ok |
| futures-intrusive | crate | MIT OR Apache-2.0 | ok |
| futures-io | crate | MIT OR Apache-2.0 | ok |
| futures-lite | crate | Apache-2.0 OR MIT | ok |
| futures-macro | crate | MIT OR Apache-2.0 | ok |
| futures-sink | crate | MIT OR Apache-2.0 | ok |
| futures-task | crate | MIT OR Apache-2.0 | ok |
| futures-util | crate | MIT OR Apache-2.0 | ok |
| generic-array | crate | MIT | ok |
| gethostname | crate | Apache-2.0 | ok |
| getopts | crate | MIT OR Apache-2.0 | ok |
| getrandom | crate | MIT OR Apache-2.0 | ok |
| gif | crate | MIT OR Apache-2.0 | ok |
| gimli | crate | MIT OR Apache-2.0 | ok |
| glow | crate | MIT OR Apache-2.0 OR Zlib | ok |
| gpu-allocator | crate | MIT OR Apache-2.0 | ok |
| gpui | crate | Apache-2.0 | ok |
| gpui-base | crate | Apache-2.0 | ok |
| gpui-kit | crate | Apache-2.0 | ok |
| gpui-macros | crate | Apache-2.0 | ok |
| gpui-pre-macros | crate | Apache-2.0 | ok |
| gpui_derive_refineable | crate | Apache-2.0 | ok |
| gpui_http_client | crate | Apache-2.0 | ok |
| gpui_platform | crate | Apache-2.0 | ok |
| gpui_platform_apple | crate | Apache-2.0 | ok |
| gpui_platform_linux | crate | Apache-2.0 | ok |
| gpui_platform_macos | crate | Apache-2.0 | ok |
| gpui_platform_windows | crate | Apache-2.0 | ok |
| gpui_refineable | crate | Apache-2.0 | ok |
| gpui_renderer_d3d11 | crate | Apache-2.0 | ok |
| gpui_renderer_wgpu | crate | Apache-2.0 | ok |
| gpui_scheduler | crate | Apache-2.0 | ok |
| gpui_shared_string | crate | Apache-2.0 | ok |
| gpui_sum_tree | crate | Apache-2.0 | ok |
| gpui_util | crate | Apache-2.0 | ok |
| half | crate | MIT OR Apache-2.0 | ok |
| harfrust | crate | MIT | ok |
| harper-brill | crate | Apache-2.0 | ok |
| harper-core | crate | Apache-2.0 | ok |
| harper-pos-utils | crate | Apache-2.0 | ok |
| hash32 | crate | MIT OR Apache-2.0 | ok |
| hashbrown | crate | MIT OR Apache-2.0 | ok |
| hashlink | crate | MIT OR Apache-2.0 | ok |
| heapless | crate | MIT OR Apache-2.0 | ok |
| heck | crate | MIT OR Apache-2.0 | ok |
| hex | crate | MIT OR Apache-2.0 | ok |
| hkdf | crate | MIT OR Apache-2.0 | ok |
| hmac | crate | MIT OR Apache-2.0 | ok |
| html5ever | crate | MIT OR Apache-2.0 | ok |
| http | crate | MIT OR Apache-2.0 | ok |
| http-body | crate | MIT | ok |
| http-body-util | crate | MIT | ok |
| httparse | crate | MIT OR Apache-2.0 | ok |
| hybrid-array | crate | MIT OR Apache-2.0 | ok |
| hyper | crate | MIT | ok |
| hyper-tls | crate | MIT/Apache-2.0 | ok |
| hyper-util | crate | MIT | ok |
| iana-time-zone | crate | MIT OR Apache-2.0 | ok |
| icu_collections | crate | Unicode-3.0 | ok |
| icu_locale_core | crate | Unicode-3.0 | ok |
| icu_locale_fallback | crate | Unicode-3.0 | ok |
| icu_locale_fallback_data | crate | Unicode-3.0 | ok |
| icu_normalizer | crate | Unicode-3.0 | ok |
| icu_normalizer_data | crate | Unicode-3.0 | ok |
| icu_properties | crate | Unicode-3.0 | ok |
| icu_properties_data | crate | Unicode-3.0 | ok |
| icu_provider | crate | Unicode-3.0 | ok |
| icu_segmenter | crate | Unicode-3.0 | ok |
| icu_segmenter_data | crate | Unicode-3.0 | ok |
| ident_case | crate | MIT/Apache-2.0 | ok |
| idna | crate | MIT OR Apache-2.0 | ok |
| idna_adapter | crate | Apache-2.0 OR MIT | ok |
| image | crate | MIT OR Apache-2.0 | ok |
| image-webp | crate | MIT OR Apache-2.0 | ok |
| imagesize | crate | MIT | ok |
| indexmap | crate | Apache-2.0 OR MIT | ok |
| inout | crate | MIT OR Apache-2.0 | ok |
| inventory | crate | MIT OR Apache-2.0 | ok |
| ipnet | crate | MIT OR Apache-2.0 | ok |
| is-docker | crate | MIT | ok |
| is-macro | crate | Apache-2.0 | ok |
| is-wsl | crate | MIT | ok |
| is_terminal_polyfill | crate | MIT OR Apache-2.0 | ok |
| itertools | crate | MIT OR Apache-2.0 | ok |
| itoa | crate | MIT OR Apache-2.0 | ok |
| jiff | crate | Unlicense OR MIT | ok |
| jiff-core | crate | Unlicense OR MIT | ok |
| jiff-tzdb | crate | Unlicense OR MIT | ok |
| jiff-tzdb-platform | crate | Unlicense OR MIT | ok |
| jobserver | crate | MIT OR Apache-2.0 | ok |
| jsonschema | crate | MIT | ok |
| jsonschema-regex | crate | MIT | ok |
| jsonschema-value | crate | MIT | ok |
| khronos-egl | crate | MIT/Apache-2.0 | ok |
| kurbo | crate | Apache-2.0 OR MIT | ok |
| lazy_static | crate | MIT OR Apache-2.0 | ok |
| lebe | crate | BSD-3-Clause | ok |
| levenshtein_automata | crate | MIT | ok |
| libc | crate | MIT OR Apache-2.0 | ok |
| libloading | crate | ISC | ok |
| libm | crate | MIT | ok |
| libsqlite3-sys | crate | MIT | ok |
| linebender_resource_handle | crate | Apache-2.0 OR MIT | ok |
| link-section | crate | Apache-2.0 OR MIT | ok |
| linktime-proc-macro | crate | Apache-2.0 OR MIT | ok |
| linux-raw-sys | crate | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | ok |
| litemap | crate | Unicode-3.0 | ok |
| litrs | crate | MIT OR Apache-2.0 | ok |
| lock_api | crate | MIT OR Apache-2.0 | ok |
| log | crate | MIT OR Apache-2.0 | ok |
| lru | crate | MIT | ok |
| lsp-types | crate | MIT | ok |
| lyon_geom | crate | MIT OR Apache-2.0 | ok |
| lyon_path | crate | MIT OR Apache-2.0 | ok |
| lzma-rs | crate | MIT | ok |
| lzma-sys | crate | MIT/Apache-2.0 | ok |
| mac | crate | MIT/Apache-2.0 | ok |
| mach2 | crate | BSD-2-Clause OR MIT OR Apache-2.0 | ok |
| macro_rules_attribute | crate | Apache-2.0 OR MIT OR Zlib | ok |
| macro_rules_attribute-proc_macro | crate | Apache-2.0 OR MIT OR Zlib | ok |
| maplit | crate | MIT/Apache-2.0 | ok |
| markdown | crate | MIT | ok |
| markup5ever | crate | MIT OR Apache-2.0 | ok |
| markup5ever_rcdom | crate | MIT OR Apache-2.0 | ok |
| matchers | crate | MIT | ok |
| matrixmultiply | crate | MIT/Apache-2.0 | ok |
| md-5 | crate | MIT OR Apache-2.0 | ok |
| memchr | crate | Unlicense OR MIT | ok |
| memmap2 | crate | MIT OR Apache-2.0 | ok |
| micromap | crate | MIT | ok |
| miniz_oxide | crate | MIT OR Zlib OR Apache-2.0 | ok |
| mio | crate | MIT | ok |
| moxcms | crate | BSD-3-Clause OR Apache-2.0 | ok |
| multiversion | crate | MIT OR Apache-2.0 | ok |
| multiversion-macros | crate | MIT OR Apache-2.0 | ok |
| naga | crate | MIT OR Apache-2.0 | ok |
| naga-types | crate | MIT OR Apache-2.0 | ok |
| native-tls | crate | MIT OR Apache-2.0 | ok |
| ndarray | crate | MIT OR Apache-2.0 | ok |
| new_debug_unreachable | crate | MIT | ok |
| notify-rust | crate | MIT/Apache-2.0 | ok |
| ntapi | crate | Apache-2.0 OR MIT | ok |
| nu-ansi-term | crate | MIT | ok |
| num | crate | MIT OR Apache-2.0 | ok |
| num-bigint | crate | MIT OR Apache-2.0 | ok |
| num-bigint-dig | crate | MIT/Apache-2.0 | ok |
| num-cmp | crate | MIT/Apache-2.0 | ok |
| num-complex | crate | MIT OR Apache-2.0 | ok |
| num-conv | crate | MIT OR Apache-2.0 | ok |
| num-integer | crate | MIT OR Apache-2.0 | ok |
| num-iter | crate | MIT OR Apache-2.0 | ok |
| num-rational | crate | MIT OR Apache-2.0 | ok |
| num-traits | crate | MIT OR Apache-2.0 | ok |
| num_cpus | crate | MIT OR Apache-2.0 | ok |
| objc-sys | crate | MIT | ok |
| objc2 | crate | MIT | ok |
| objc2-app-kit | crate | Zlib OR Apache-2.0 OR MIT | ok |
| objc2-audio-toolbox | crate | Zlib OR Apache-2.0 OR MIT | ok |
| objc2-cloud-kit | crate | Zlib OR Apache-2.0 OR MIT | ok |
| objc2-core-audio | crate | Zlib OR Apache-2.0 OR MIT | ok |
| objc2-core-audio-types | crate | Zlib OR Apache-2.0 OR MIT | ok |
| objc2-core-data | crate | Zlib OR Apache-2.0 OR MIT | ok |
| objc2-core-foundation | crate | Zlib OR Apache-2.0 OR MIT | ok |
| objc2-core-graphics | crate | Zlib OR Apache-2.0 OR MIT | ok |
| objc2-core-image | crate | Zlib OR Apache-2.0 OR MIT | ok |
| objc2-core-text | crate | Zlib OR Apache-2.0 OR MIT | ok |
| objc2-core-video | crate | Zlib OR Apache-2.0 OR MIT | ok |
| objc2-encode | crate | MIT | ok |
| objc2-foundation | crate | MIT | ok |
| objc2-io-kit | crate | Zlib OR Apache-2.0 OR MIT | ok |
| objc2-metal | crate | Zlib OR Apache-2.0 OR MIT | ok |
| objc2-quartz-core | crate | Zlib OR Apache-2.0 OR MIT | ok |
| objc2-security | crate | Zlib OR Apache-2.0 OR MIT | ok |
| objc2-uniform-type-identifiers | crate | Zlib OR Apache-2.0 OR MIT | ok |
| objc2-user-notifications | crate | Zlib OR Apache-2.0 OR MIT | ok |
| object | crate | Apache-2.0 OR MIT | ok |
| once_cell | crate | MIT OR Apache-2.0 | ok |
| once_cell_polyfill | crate | MIT OR Apache-2.0 | ok |
| oo7 | crate | MIT | ok |
| open | crate | MIT | ok |
| openssl | crate | Apache-2.0 | ok |
| openssl-macros | crate | MIT/Apache-2.0 | ok |
| openssl-probe | crate | MIT OR Apache-2.0 | ok |
| openssl-sys | crate | MIT | ok |
| option-ext | crate | MPL-2.0 | ok |
| ordered-float | crate | MIT | ok |
| ordered-stream | crate | MIT OR Apache-2.0 | ok |
| outref | crate | MIT | ok |
| parking | crate | Apache-2.0 OR MIT | ok |
| parking_lot | crate | MIT OR Apache-2.0 | ok |
| parking_lot_core | crate | MIT OR Apache-2.0 | ok |
| paste | crate | MIT OR Apache-2.0 | ok |
| pastey | crate | MIT OR Apache-2.0 | ok |
| pathfinder_geometry | crate | MIT/Apache-2.0 | ok |
| pathfinder_simd | crate | MIT OR Apache-2.0 | ok |
| pbkdf2 | crate | MIT OR Apache-2.0 | ok |
| percent-encoding | crate | MIT OR Apache-2.0 | ok |
| phf | crate | MIT | ok |
| phf_codegen | crate | MIT | ok |
| phf_generator | crate | MIT | ok |
| phf_macros | crate | MIT | ok |
| phf_shared | crate | MIT | ok |
| pico-args | crate | MIT | ok |
| pin-project | crate | Apache-2.0 OR MIT | ok |
| pin-project-internal | crate | Apache-2.0 OR MIT | ok |
| pin-project-lite | crate | Apache-2.0 OR MIT | ok |
| piper | crate | MIT OR Apache-2.0 | ok |
| pkg-config | crate | MIT OR Apache-2.0 | ok |
| png | crate | MIT OR Apache-2.0 | ok |
| polling | crate | Apache-2.0 OR MIT | ok |
| pollster | crate | Apache-2.0/MIT | ok |
| polycool | crate | MIT OR Apache-2.0 | ok |
| portable-atomic | crate | Apache-2.0 OR MIT | ok |
| potential_utf | crate | Unicode-3.0 | ok |
| powerfmt | crate | MIT OR Apache-2.0 | ok |
| ppv-lite86 | crate | MIT OR Apache-2.0 | ok |
| precomputed-hash | crate | MIT | ok |
| presser | crate | MIT OR Apache-2.0 | ok |
| primal-check | crate | MIT OR Apache-2.0 | ok |
| proc-macro-crate | crate | MIT OR Apache-2.0 | ok |
| proc-macro2 | crate | MIT OR Apache-2.0 | ok |
| profiling | crate | MIT OR Apache-2.0 | ok |
| profiling-procmacros | crate | MIT OR Apache-2.0 | ok |
| pulldown-cmark | crate | MIT | ok |
| pulldown-cmark-escape | crate | MIT | ok |
| pxfm | crate | BSD-3-Clause OR Apache-2.0 | ok |
| qoi | crate | MIT/Apache-2.0 | ok |
| quick-error | crate | MIT/Apache-2.0 | ok |
| quick-xml | crate | MIT | ok |
| quote | crate | MIT OR Apache-2.0 | ok |
| rand | crate | MIT OR Apache-2.0 | ok |
| rand_chacha | crate | MIT OR Apache-2.0 | ok |
| rand_core | crate | MIT OR Apache-2.0 | ok |
| rand_distr | crate | MIT OR Apache-2.0 | ok |
| rangemap | crate | MIT/Apache-2.0 | ok |
| raw-window-handle | crate | MIT OR Apache-2.0 OR Zlib | ok |
| rawpointer | crate | MIT/Apache-2.0 | ok |
| rayon | crate | MIT OR Apache-2.0 | ok |
| rayon-core | crate | MIT OR Apache-2.0 | ok |
| read-fonts | crate | MIT OR Apache-2.0 | ok |
| realfft | crate | MIT | ok |
| ref-cast | crate | MIT OR Apache-2.0 | ok |
| ref-cast-impl | crate | MIT OR Apache-2.0 | ok |
| referencing | crate | MIT | ok |
| regex | crate | MIT OR Apache-2.0 | ok |
| regex-automata | crate | MIT OR Apache-2.0 | ok |
| regex-syntax | crate | MIT OR Apache-2.0 | ok |
| renderdoc-sys | crate | MIT OR Apache-2.0 | ok |
| reqwest | crate | MIT OR Apache-2.0 | ok |
| resvg | crate | Apache-2.0 OR MIT | ok |
| rgb | crate | MIT | ok |
| ring | crate | Apache-2.0 AND ISC | ok |
| rmp | crate | MIT | ok |
| rmp-serde | crate | MIT | ok |
| ropey | crate | MIT OR Apache-2.0 | ok |
| roxmltree | crate | MIT OR Apache-2.0 | ok |
| rs-conllu | crate | MIT OR Apache-2.0 | ok |
| rtrb | crate | MIT OR Apache-2.0 | ok |
| rubato | crate | MIT OR Apache-2.0 | ok |
| rustc-demangle | crate | MIT/Apache-2.0 | ok |
| rustc-hash | crate | Apache-2.0/MIT | ok |
| rustc_version | crate | MIT OR Apache-2.0 | ok |
| rustfft | crate | MIT OR Apache-2.0 | ok |
| rustix | crate | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | ok |
| rustls | crate | Apache-2.0 OR ISC OR MIT | ok |
| rustls-pki-types | crate | MIT OR Apache-2.0 | ok |
| rustls-webpki | crate | ISC | ok |
| ryu | crate | Apache-2.0 OR BSL-1.0 | ok |
| same-file | crate | Unlicense/MIT | ok |
| schannel | crate | MIT | ok |
| schemars | crate | MIT | ok |
| schemars_derive | crate | MIT | ok |
| scoped-tls | crate | MIT/Apache-2.0 | ok |
| scopeguard | crate | MIT OR Apache-2.0 | ok |
| seahash | crate | MIT | ok |
| security-framework | crate | MIT OR Apache-2.0 | ok |
| security-framework-sys | crate | MIT OR Apache-2.0 | ok |
| self_cell | crate | Apache-2.0 OR GPL-2.0-only | ok |
| semver | crate | MIT OR Apache-2.0 | ok |
| serde | crate | MIT OR Apache-2.0 | ok |
| serde_bytes | crate | MIT OR Apache-2.0 | ok |
| serde_core | crate | MIT OR Apache-2.0 | ok |
| serde_derive | crate | MIT OR Apache-2.0 | ok |
| serde_derive_internals | crate | MIT OR Apache-2.0 | ok |
| serde_json | crate | MIT OR Apache-2.0 | ok |
| serde_repr | crate | MIT OR Apache-2.0 | ok |
| serde_spanned | crate | MIT OR Apache-2.0 | ok |
| serde_urlencoded | crate | MIT/Apache-2.0 | ok |
| sha1 | crate | MIT OR Apache-2.0 | ok |
| sha1_smol | crate | BSD-3-Clause | ok |
| sha2 | crate | MIT OR Apache-2.0 | ok |
| sharded-slab | crate | MIT | ok |
| sherpa-onnx | crate | Apache-2.0 | ok |
| sherpa-onnx-sys | crate | Apache-2.0 | ok |
| shlex | crate | MIT OR Apache-2.0 | ok |
| signal-hook-registry | crate | MIT OR Apache-2.0 | ok |
| simd-adler32 | crate | MIT | ok |
| simplecss | crate | Apache-2.0 OR MIT | ok |
| siphasher | crate | MIT OR Apache-2.0 | ok |
| skrifa | crate | MIT OR Apache-2.0 | ok |
| slab | crate | MIT | ok |
| slotmap | crate | Zlib | ok |
| smallvec | crate | MIT OR Apache-2.0 | ok |
| smol | crate | Apache-2.0 OR MIT | ok |
| smol_str | crate | MIT OR Apache-2.0 | ok |
| socket2 | crate | MIT OR Apache-2.0 | ok |
| spin | crate | MIT | ok |
| spirv | crate | Apache-2.0 | ok |
| sqlx | crate | MIT OR Apache-2.0 | ok |
| sqlx-core | crate | MIT OR Apache-2.0 | ok |
| sqlx-sqlite | crate | MIT OR Apache-2.0 | ok |
| stable_deref_trait | crate | MIT OR Apache-2.0 | ok |
| static_assertions | crate | MIT OR Apache-2.0 | ok |
| str_indices | crate | MIT OR Apache-2.0 | ok |
| strength_reduce | crate | MIT OR Apache-2.0 | ok |
| strict-num | crate | MIT | ok |
| string_cache | crate | MIT OR Apache-2.0 | ok |
| string_cache_codegen | crate | MIT OR Apache-2.0 | ok |
| strsim | crate | MIT | ok |
| strum | crate | MIT | ok |
| strum_macros | crate | MIT | ok |
| subtle | crate | BSD-3-Clause | ok |
| svg_fmt | crate | MIT/Apache-2.0 | ok |
| svgtypes | crate | Apache-2.0 OR MIT | ok |
| swash | crate | Apache-2.0 OR MIT | ok |
| syn | crate | MIT OR Apache-2.0 | ok |
| sync_wrapper | crate | Apache-2.0 | ok |
| synstructure | crate | MIT | ok |
| sys-locale | crate | MIT OR Apache-2.0 | ok |
| sysinfo | crate | MIT | ok |
| taffy | crate | MIT | ok |
| tar | crate | MIT OR Apache-2.0 | ok |
| target-features | crate | MIT OR Apache-2.0 | ok |
| tempfile | crate | MIT OR Apache-2.0 | ok |
| tendril | crate | MIT/Apache-2.0 | ok |
| thiserror | crate | MIT OR Apache-2.0 | ok |
| thiserror-impl | crate | MIT OR Apache-2.0 | ok |
| thread_local | crate | MIT OR Apache-2.0 | ok |
| tiff | crate | MIT | ok |
| time | crate | MIT OR Apache-2.0 | ok |
| time-core | crate | MIT OR Apache-2.0 | ok |
| tiny-keccak | crate | CC0-1.0 | ok |
| tiny-skia | crate | BSD-3-Clause | ok |
| tiny-skia-path | crate | BSD-3-Clause | ok |
| tinystr | crate | Unicode-3.0 | ok |
| tinyvec | crate | Zlib OR Apache-2.0 OR MIT | ok |
| tokio | crate | MIT | ok |
| tokio-macros | crate | MIT | ok |
| tokio-native-tls | crate | MIT | ok |
| tokio-stream | crate | MIT | ok |
| tokio-util | crate | MIT | ok |
| toml | crate | MIT OR Apache-2.0 | ok |
| toml_datetime | crate | MIT OR Apache-2.0 | ok |
| toml_edit | crate | MIT OR Apache-2.0 | ok |
| toml_parser | crate | MIT OR Apache-2.0 | ok |
| toml_writer | crate | MIT OR Apache-2.0 | ok |
| tower | crate | MIT | ok |
| tower-http | crate | MIT | ok |
| tower-layer | crate | MIT | ok |
| tower-service | crate | MIT | ok |
| tracing | crate | MIT | ok |
| tracing-attributes | crate | MIT | ok |
| tracing-core | crate | MIT | ok |
| tracing-log | crate | MIT | ok |
| tracing-subscriber | crate | MIT | ok |
| transpose | crate | MIT OR Apache-2.0 | ok |
| try-lock | crate | MIT | ok |
| ttf-parser | crate | MIT OR Apache-2.0 | ok |
| typenum | crate | MIT OR Apache-2.0 | ok |
| unicase | crate | MIT OR Apache-2.0 | ok |
| unicode-bidi | crate | MIT OR Apache-2.0 | ok |
| unicode-blocks | crate | MIT | ok |
| unicode-general-category | crate | Apache-2.0 | ok |
| unicode-id | crate | MIT OR Apache-2.0 | ok |
| unicode-ident | crate | (MIT OR Apache-2.0) AND Unicode-3.0 | ok |
| unicode-linebreak | crate | Apache-2.0 | ok |
| unicode-script | crate | MIT OR Apache-2.0 | ok |
| unicode-segmentation | crate | MIT OR Apache-2.0 | ok |
| unicode-vo | crate | MIT/Apache-2.0 | ok |
| unicode-width | crate | MIT OR Apache-2.0 | ok |
| unicode-xid | crate | MIT OR Apache-2.0 | ok |
| untrusted | crate | ISC | ok |
| unty | crate | MIT OR Apache-2.0 | ok |
| ureq | crate | MIT OR Apache-2.0 | ok |
| url | crate | MIT OR Apache-2.0 | ok |
| usvg | crate | Apache-2.0 OR MIT | ok |
| utf-8 | crate | MIT OR Apache-2.0 | ok |
| utf8_iter | crate | Apache-2.0 OR MIT | ok |
| utf8parse | crate | Apache-2.0 OR MIT | ok |
| uuid | crate | Apache-2.0 OR MIT | ok |
| uuid-simd | crate | MIT | ok |
| vcpkg | crate | MIT/Apache-2.0 | ok |
| version_check | crate | MIT/Apache-2.0 | ok |
| visibility | crate | Zlib OR MIT OR Apache-2.0 | ok |
| vsimd | crate | MIT | ok |
| vswhom | crate | MIT | ok |
| vswhom-sys | crate | MIT | ok |
| waker-fn | crate | Apache-2.0 OR MIT | ok |
| walkdir | crate | Unlicense/MIT | ok |
| want | crate | MIT | ok |
| wayland-backend | crate | MIT | ok |
| wayland-client | crate | MIT | ok |
| wayland-cursor | crate | MIT | ok |
| wayland-protocols | crate | MIT | ok |
| wayland-protocols-plasma | crate | MIT | ok |
| wayland-protocols-wlr | crate | MIT | ok |
| wayland-scanner | crate | MIT | ok |
| wayland-sys | crate | MIT | ok |
| web-time | crate | MIT OR Apache-2.0 | ok |
| web_atoms | crate | MIT OR Apache-2.0 | ok |
| webpki-roots | crate | CDLA-Permissive-2.0 | ok |
| weezl | crate | MIT OR Apache-2.0 | ok |
| wgpu | crate | MIT OR Apache-2.0 | ok |
| wgpu-core | crate | MIT OR Apache-2.0 | ok |
| wgpu-core-deps-linux-android-bsd | crate | MIT OR Apache-2.0 | ok |
| wgpu-hal | crate | MIT OR Apache-2.0 | ok |
| wgpu-naga-bridge | crate | MIT OR Apache-2.0 | ok |
| wgpu-sync | crate | MIT OR Apache-2.0 | ok |
| wgpu-types | crate | MIT OR Apache-2.0 | ok |
| which | crate | MIT | ok |
| winapi | crate | MIT/Apache-2.0 | ok |
| winapi-util | crate | Unlicense OR MIT | ok |
| windowfunctions | crate | MIT | ok |
| windows | crate | MIT OR Apache-2.0 | ok |
| windows-collections | crate | MIT OR Apache-2.0 | ok |
| windows-core | crate | MIT OR Apache-2.0 | ok |
| windows-future | crate | MIT OR Apache-2.0 | ok |
| windows-implement | crate | MIT OR Apache-2.0 | ok |
| windows-interface | crate | MIT OR Apache-2.0 | ok |
| windows-link | crate | MIT OR Apache-2.0 | ok |
| windows-numerics | crate | MIT OR Apache-2.0 | ok |
| windows-registry | crate | MIT OR Apache-2.0 | ok |
| windows-result | crate | MIT OR Apache-2.0 | ok |
| windows-strings | crate | MIT OR Apache-2.0 | ok |
| windows-sys | crate | MIT OR Apache-2.0 | ok |
| windows-threading | crate | MIT OR Apache-2.0 | ok |
| winnow | crate | MIT | ok |
| winreg | crate | MIT | ok |
| writeable | crate | Unicode-3.0 | ok |
| x11rb | crate | MIT OR Apache-2.0 | ok |
| x11rb-protocol | crate | MIT OR Apache-2.0 | ok |
| xattr | crate | MIT OR Apache-2.0 | ok |
| xcursor | crate | MIT | ok |
| xkbcommon | crate | MIT | ok |
| xkeysym | crate | MIT OR Apache-2.0 OR Zlib | ok |
| xml5ever | crate | MIT OR Apache-2.0 | ok |
| xmlwriter | crate | MIT | ok |
| xz2 | crate | MIT/Apache-2.0 | ok |
| yazi | crate | Apache-2.0 OR MIT | ok |
| yeslogic-fontconfig-sys | crate | MIT | ok |
| yoke | crate | Unicode-3.0 | ok |
| yoke-derive | crate | Unicode-3.0 | ok |
| zbus | crate | MIT | ok |
| zbus-lockstep | crate | MIT | ok |
| zbus-lockstep-macros | crate | MIT | ok |
| zbus_macros | crate | MIT | ok |
| zbus_names | crate | MIT | ok |
| zbus_utils | crate | MIT | ok |
| zbus_xml | crate | MIT | ok |
| zcheapstr | crate | MIT | ok |
| zed-font-kit | crate | MIT OR Apache-2.0 | ok |
| zed-xim | crate | MIT | ok |
| zed-xim-ctext | crate | MIT | ok |
| zed-xim-parser | crate | MIT | ok |
| zeno | crate | Apache-2.0 OR MIT | ok |
| zerocopy | crate | BSD-2-Clause OR Apache-2.0 OR MIT | ok |
| zerocopy-derive | crate | BSD-2-Clause OR Apache-2.0 OR MIT | ok |
| zerofrom | crate | Unicode-3.0 | ok |
| zerofrom-derive | crate | Unicode-3.0 | ok |
| zeroize | crate | Apache-2.0 OR MIT | ok |
| zeroize_derive | crate | Apache-2.0 OR MIT | ok |
| zerotrie | crate | Unicode-3.0 | ok |
| zerovec | crate | Unicode-3.0 | ok |
| zerovec-derive | crate | Unicode-3.0 | ok |
| zgvariant | crate | MIT | ok |
| zgvariant_derive | crate | MIT | ok |
| zip | crate | MIT | ok |
| zmij | crate | MIT | ok |
| zopfli | crate | Apache-2.0 | ok |
| zruntime | crate | MIT | ok |
| zstd | crate | MIT | ok |
| zstd-safe | crate | BSD-3-Clause | ok |
| zstd-sys | crate | BSD-3-Clause | ok |
| zune-core | crate | MIT OR Apache-2.0 OR Zlib | ok |
| zune-inflate | crate | MIT OR Apache-2.0 OR Zlib | ok |
| zune-jpeg | crate | MIT OR Apache-2.0 OR Zlib | ok |
| zvariant | crate | MIT | ok |
| zvariant_derive | crate | MIT | ok |
| zvariant_utils | crate | MIT | ok |
| Eigen | library | MPL-2.0 | ok |
| KISS FFT | library | BSD-3-Clause | ok |
| ONNX Runtime | library | MIT | ok |
| OpenFst | library | Apache-2.0 | ok |
| hclust-cpp | library | BSD-2-Clause | ok |
| kaldi-decoder | library | Apache-2.0 | ok |
| kaldi-native-fbank | library | Apache-2.0 | ok |
| kaldifst | library | Apache-2.0 | ok |
| nlohmann/json | library | MIT | ok |
| sherpa-onnx | library | Apache-2.0 | ok |
| simple-sentencepiece | library | Apache-2.0 | ok |
| Atkinson Hyperlegible Next | font | OFL-1.1 | ok |
| stt-whisper-base-en | model | MIT | ok |
| tts-supertonic-3 | model | OpenRAIL-M | ok |
| vad-silero | model | MIT | ok |
| .env.example | release | Apache-2.0 | ok |
| LICENSE | release | Apache-2.0 | ok |
| LICENSE-CONTENT | release | CC-BY-SA-4.0 | ok |
| NOTICE | release | Apache-2.0 | ok |
| README.md | release | Apache-2.0 | ok |
| curriculum/catalogs | release | CC-BY-SA-4.0 | ok |
| curriculum/units | release | CC-BY-SA-4.0 | ok |
| lumingo.exe | release | Apache-2.0 | ok |
| models/manifest.toml | release | Apache-2.0 | ok |

The attribution table below has one row per shipped item whose licence asks
for something the package's own metadata cannot carry: the notice is written
here, in this project's own words, and `scripts/gen-notices.mjs` reads it from
this table and renders it under the item's own line in `NOTICE`. An item whose
licence needs no notice gets no row (a `library` and a `model` always get one), because the licence the build states is
the whole of the permission. A row here for an item the build does not ship
is a false claim, and a shipped item that needs a notice but has no row here
is a notice that was left out; `scripts/check-license-register.mjs` fails on
both.

The columns are `Item`, `Kind` and `Notice`, and a row is keyed on the item's
name **and** its kind, the way the machine table is. A row whose name and kind name nothing the build ships is a notice
that goes nowhere, and two rows for the same name and kind are two notices for
one component; the check fails on both.

| Item | Kind | Notice |
|---|---|---|
| colored | crate | Unmodified, used as a dependency of harper-core 0.68.0. Its source is at https://crates.io/crates/colored and the Mozilla Public License 2.0 text is at https://www.mozilla.org/MPL/2.0/ |
| cssparser | crate | Unmodified, used as a dependency of harper-core 0.68.0. Its source is at https://crates.io/crates/cssparser and the Mozilla Public License 2.0 text is at https://www.mozilla.org/MPL/2.0/ |
| dtoa-short | crate | Unmodified, used as a dependency of harper-core 0.68.0. Its source is at https://crates.io/crates/dtoa-short and the Mozilla Public License 2.0 text is at https://www.mozilla.org/MPL/2.0/ |
| option-ext | crate | Unmodified, used as a dependency of GPUI, in the Linux program only. Its source is at https://crates.io/crates/option-ext and the Mozilla Public License 2.0 text is at https://www.mozilla.org/MPL/2.0/ |
| Eigen | library | Version 5.0.1, unmodified, used inside sherpa-onnx and kaldi-decoder. Its source is at https://gitlab.com/libeigen/eigen/-/tree/5.0.1 and the Mozilla Public License 2.0 text is at https://www.mozilla.org/MPL/2.0/ |
| hclust-cpp | library | Copyright 2011 Daniel Müllner; copyright 2018 Christoph Dalitz. Source and licence text: https://github.com/csukuangfj/hclust-cpp/tree/2026-02-25 |
| kaldi-decoder | library | Source and licence text: https://github.com/k2-fsa/kaldi-decoder/tree/v0.3.0 |
| kaldi-native-fbank | library | Source and licence text: https://github.com/csukuangfj/kaldi-native-fbank/tree/v1.22.3 |
| kaldifst | library | Source and licence text: https://github.com/k2-fsa/kaldifst |
| KISS FFT | library | Copyright (c) 2003-2010 Mark Borgerding. Source and licence text: https://github.com/mborgerding/kissfft |
| nlohmann/json | library | Copyright (c) 2013-2025 Niels Lohmann. Source and licence text: https://github.com/nlohmann/json/tree/v3.12.0 |
| ONNX Runtime | library | Copyright (c) Microsoft Corporation. Version 1.28.2. The notices of the software inside it are at https://github.com/microsoft/onnxruntime/blob/v1.28.2/ThirdPartyNotices.txt |
| OpenFst | library | Source and licence text: https://github.com/csukuangfj/openfst/tree/v1.8.5-2026-07-09 |
| sherpa-onnx | library | Version 1.13.8, linked without espeak-ng, piper_phonemize and ucd, which `scripts/sherpa-lib.mjs` replaces with stand-ins. Source and licence text: https://github.com/k2-fsa/sherpa-onnx/tree/v1.13.8 |
| simple-sentencepiece | library | Source and licence text: https://github.com/pkufool/simple-sentencepiece/tree/v0.7 |
| stt-whisper-base-en | model | Copyright (c) 2022 OpenAI. Exported to ONNX by the maintainer of sherpa-onnx. Licence text: https://github.com/openai/whisper/blob/main/LICENSE |
| tts-supertonic-3 | model | Copyright (c) 2026 Supertone Inc. Exported to ONNX by the maintainer of sherpa-onnx. Subject to the use restrictions of Attachment A of its licence: https://huggingface.co/Supertone/supertonic-3/blob/3cadd1ee6394adea1bd021217a0e650ede09a323/LICENSE |
| vad-silero | model | Copyright (c) 2020-present Silero Team. Licence text: https://github.com/snakers4/silero-vad/blob/master/LICENSE |
