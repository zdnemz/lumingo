# Models

Lumingo keeps a list of the speech models it expects to use: the ones that
listen to the learner, turn speech into text, speak back, and score
pronunciation. The list is [`models/manifest.toml`](../models/manifest.toml).
It is the only source of download locations; no other file in the repository
names one.

None of them is in the release. Three can be downloaded from inside the app, one
for each part of the voice. The rest are candidates, and the section *What can be
downloaded* below says what stops them.

## What the models are for

There are four roles. The `role` field of a manifest entry is one of them, and
each role is a separate engine with its own files.

**Voice activity detection (`vad`).** The `Vad` trait in the `speech` crate
consumes one frame of 16 kHz mono audio and returns the probability that the
frame holds speech. It is what tells the program that the learner has started
and that the learner has stopped, so an utterance has a beginning and an end
and the microphone is not left open between them.

**Speech-to-text (`stt`).** The `SttEngine` trait turns the learner's audio
into a `Transcript` of words with their timings. That transcript is what the
tutor's analysis and the practice scoring read: the words the learner actually
produced, and when each one landed.

**Text-to-speech (`tts`).** The `TtsEngine` trait reads text and streams PCM
chunks back, so the tutor's lines and the sentences of a lesson are spoken
aloud instead of only being shown.

**Pronunciation scoring (`pron`).** The `pron-engine` crate turns a reference
text into phonemes, forces an alignment against the posteriors of a phoneme
recogniser, and scores the result. The model behind it is the one this role
installs; the rest of that crate is plain functions over plain data and is
tested without a model.

These four are the speech models, and they are a different thing from the
tutor's own text. The tutor's text — the scenario, the learner's message, the
tutor's reply — is sent to the AI provider the user has chosen, over that
provider's own connection. Nothing on this page is involved in that. The
models listed here would sit on the learner's machine and do the listening,
the speaking and the scoring: the provider supplies the tutor's text, and the
text-to-speech model is what would speak that text aloud.

## The candidate models

Eight entries. The ids, the roles, the engines, the licences and the versions are
copied from the manifest. A `candidate` has a recorded size of `0`, because
nothing has been measured yet.

| Id | Role | Engine | Licence | Version | Source |
|---|---|---|---|---|---|
| `vad-silero` | `vad` | `sherpa-onnx` | MIT | 2025-07-11 | https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models |
| `stt-whisper-base-en` | `stt` | `sherpa-onnx` | MIT | base.en-int8-59eea950 | https://huggingface.co/csukuangfj/sherpa-onnx-whisper-base.en |
| `stt-whisper-small-en` | `stt` | `sherpa-onnx` | MIT | candidate | https://huggingface.co/csukuangfj/sherpa-onnx-whisper-small.en |
| `stt-moonshine-english` | `stt` | `sherpa-onnx` | MIT | candidate | https://huggingface.co/csukuangfj2/sherpa-onnx-moonshine-base-en-quantized-2026-02-27 |
| `stt-parakeet-tdt` | `stt` | `sherpa-onnx` | CC-BY-4.0 | candidate | https://huggingface.co/csukuangfj/sherpa-onnx-nemo-parakeet-tdt-0.6b-v2-int8 |
| `tts-supertonic-3` | `tts` | `sherpa-onnx` | OpenRAIL-M | 3-int8-2026-05-11 | https://huggingface.co/csukuangfj2/sherpa-onnx-supertonic-3-tts-int8-2026-05-11 |
| `pron-wav2vec2-lv-60-espeak` | `pron` | `ort` | Apache-2.0 | candidate | https://huggingface.co/facebook/wav2vec2-lv-60-espeak-cv-ft |
| `pron-zipa-small` | `pron` | `ort` | unknown | candidate | none recorded in the manifest |

The first six rows name the place the files are fetched from: the ONNX exports
that the maintainer of sherpa-onnx publishes, at a fixed revision that the
manifest spells out. The model cards of the original authors are where the
licences are read. `pron-wav2vec2-lv-60-espeak` still names a project page, and
`pron-zipa-small` names nothing.

Each entry also carries a `notes` field in the manifest saying what is still
unverified. The points that decide something:

- `stt-whisper-base-en`: the first `stt` entry, so it is the one learners are
  offered.
- `stt-moonshine-english`: English models only, because the other languages
  are non-commercial and are excluded in the register.
- `stt-parakeet-tdt`: attribution is required, so a NOTICE line has to be added
  when it is chosen. At about 661 MB it may be too heavy for 8 GB of memory.
- `tts-supertonic-3`: the use restrictions of OpenRAIL-M must be read in full
  and put in `license_text` before this entry is downloadable.
- `pron-wav2vec2-lv-60-espeak` and `pron-zipa-small`: nothing in the app can use
  them yet, and their licences are not confirmed.

The manifest fields are described field by field in
[`models/README.md`](../models/README.md).

## Download hosts

The `source` URLs of the entries above point at two hosts: `github.com` and
`huggingface.co`. `github.com` carries the Silero VAD file; `huggingface.co`
carries the Whisper, Moonshine, Parakeet and Supertonic files and the wav2vec2
model card.

Those two are the hosts the manifest names, and the manifest is where a
download starts from. The rule the download path enforces is on the URL, not on
the host: every URL, and every redirect target, must be `https` (plain `http` is
accepted for the loopback address only), and a URL that carries credentials is
refused. A redirect is checked with that same rule and then followed, so the
path does not pin the host: a redirect may reach another `https` host than the
one the manifest named. There is no fallback host, no mirror and no other
address in the code.

A provider's own host is a separate thing and is not in that list. When the
tutor's text goes to the AI provider the user has chosen, that request goes to
the host that provider profile names, and the models above have nothing to do
with it. See [PRIVACY.md](PRIVACY.md) for what leaves the machine and where.

## What can be downloaded

`vad-silero` (0.6 MB), `stt-whisper-base-en` (161 MB) and `tts-supertonic-3`
(145 MB). Their files were downloaded from the source and measured on
2026-12-29, and the checksums agree with the ones the two hosts publish.

Every other entry is a `candidate` with an empty `files` list. The code refuses
it before it opens a connection. `ModelEntry::check_downloadable` returns an
error for an entry with no files, and `ModelManager::install` calls it first and
stops there. The same check refuses a file whose `sha256` is empty or is not 64
hexadecimal characters, an entry with no licence or no licence URL, and an entry
whose licence is the word `unknown`. `model-manager verify` lists the entries
that are refused and why.

The manifest is the only source of download locations. Nothing else in the
repository names a file, a host or a path to a model, and there is no bundled
copy to fall back on: no model file is stored in this repository or in the
release zip.

## Filling in a model

These are the steps for each further model. A learner needs three: one `vad`, one
`stt` and one `tts`, and those are filled in. The app offers the download only when all three
can be downloaded, and takes the first one of each role in the manifest.

1. **Read the licence at the source.** Open the model card of the original
   author. Write the name in `license`, the address of the licence text in
   `license_url` and, when it limits what people may do, the whole text in
   `license_text` with `license_review = true`.
2. **Download the files** that `[model.setup]` names, from the address in
   `source`, into an empty folder. Keep their names. For `vad-silero` that is
   one file, `silero_vad.onnx`.
3. **Measure them:**

   ```
   cargo run -p model-manager -- files <folder>
   ```

   It prints `size_bytes` and `files`. Put them in the entry in place of the
   empty ones, above `[model.setup]`.
4. **Set `version`** to the version or revision you downloaded.
5. **Update `docs/LICENSE_REGISTER.md`**, section 6, and `NOTICE` when the
   licence asks for attribution.
6. **Check the entry:**

   ```
   cargo run -p model-manager -- verify
   cargo test -p model-manager --test shipped_manifest
   cargo test -p app-core --test models
   ```

   `verify` prints `ok` for the entry. The tests fail when `[model.setup]` names
   a file that is not in `files`.
7. **Try it on Windows** with a build that has sound:

   ```
   node scripts/sherpa-lib.mjs
   cargo run --release -p lumingo-desktop --features voice
   ```

   Open Settings, then Voice, download, and try the microphone. Then talk with
   Lumi for a few minutes, and do a lesson with listening tasks.

The release workflow already builds with sound and puts `models/manifest.toml`
into the zip, so a filled entry is in the next release.

## The native library

`node scripts/sherpa-lib.mjs` makes the library the `voice` build links, in
`target/sherpa-onnx`. It fetches the archive sherpa-onnx publishes, checks its
SHA-256 and leaves espeak-ng (GPL-3.0) out of it. Run it once, and again after
`cargo clean`. Without that folder the build stops; it never falls back to the
upstream archive. `node scripts/sherpa-lib.mjs --check <program>` looks for
espeak-ng in a finished program.

The price is that voices which are read through espeak-ng (Kokoro, Kitten,
Piper, Matcha) cannot be used. The engines file refuses them.

To hear the three models work together without the app, put them in a folder
laid out as `<folder>/<model id>/<file>` and run

```
LUMINGO_MODELS_DIR=<folder> cargo test --release -p speech --features sherpa --test real_models -- --ignored --nocapture
```

The voice says a sentence, and the test passes when the recogniser writes down
the same words. It passed on 2026-12-29 on Linux and on Windows 11, with
`vad-silero`, `stt-whisper-base-en` and `tts-supertonic-3`.

## Licences

Each model carries its own licence. The manifest has a `license` field and a
`license_url` field per entry, and the two go together: an entry whose licence
is empty, or is the word `unknown`, or whose licence URL is empty, is refused
by `check_downloadable` before any request. `tts-supertonic-3` is marked
`license_review = true`, because OpenRAIL-M carries use restrictions that have
to be read in full.

The licences are recorded in `docs/LICENSE_REGISTER.md`, section 6, with the
status they are at. The licences of the three models that can be downloaded were
read at the source on 2026-12-29. The other rows are what the register expected
to find, and each stays `verify` until someone reads the licence at the source.

A download needs two things, in this order.

1. The licence notice for that model is shown and accepted. The notice carries
   the model id, the licence name, the licence URL and, when the manifest has
   it, the licence text or the use restrictions in full. An acceptance only
   counts for the same model, the same licence name and the same licence URL
   the entry carries at that moment.
2. The file is verified against the checksum recorded for it. The download
   goes to `<file>.part`, is resumed with `Range: bytes=N-` if it is
   interrupted, and is moved into place only when its SHA-256 matches the
   `sha256` in the manifest. A mismatch keeps nothing.

Nothing is fetched before the notice has been accepted, and nothing is kept
before the SHA-256 matches. The manifest says a licence with attribution
needs a NOTICE line, and `docs/LICENSE_REGISTER.md` says the same.
