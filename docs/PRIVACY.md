# Privacy

Lumingo runs on your own computer. This page says what it sends out, what it
keeps, and where each of those lives. Every statement here comes from the
program's own code.

Two things are true before any detail, and the rest of this page is the
explanation:

- Your voice stays on your device.
- Text is sent to the AI provider you choose.

## What leaves your computer

Text is sent to the AI provider you choose.

You choose the service and you pay it yourself. Lumingo ships without a key and
cannot talk to a provider without one.

The prompts carry:

- what you type,
- what is written down from your speech,
- your writing drafts,
- the lesson context inside the prompts.

Your key leaves as well, and it goes to the same place: the base URL of the
profile you are using, as the sign-in header that service expects. Nothing
else about your account is sent.

What does not leave:

- **Raw audio.** It is not sent to the provider.
- **Your voice.** It never leaves the device.

Raw audio is not kept either. The engine can keep recordings in the `audio/`
folder of the data folder, but only with a switch that is off, and this version
of the app has no control for it.

## What stays on your computer

- **The audio path.** Your microphone is read by the program on this computer.
  Audio is handled here and never reaches the network. The
  speech engines that would turn it into text also run here.
- **Your work.** Your sessions, turns, transcripts, drafts, attempts and scores
  are written to the database on this disk.
- **Your estimates.** Level estimates are computed on this computer, from the
  attempts stored here. No model output sets or states a level.
- **Your name, your device information and your usage statistics.** They stay
  here. There is no analytics and no update check, so nothing is sent to count
  your use of the program.

## Where your data is stored

Everything the program keeps lives in one folder: `%LOCALAPPDATA%\Lumingo` on
Windows (for example `C:\Users\YourName\AppData\Local\Lumingo`),
`~/Library/Application Support/Lumingo` on macOS and `~/.local/share/lumingo` on
Linux. It holds:

- `lumingo.sqlite` — the database file, with your history, your attempts and
  your settings.
- `providers.toml` — the provider profiles you add inside the program. It
  exists only if you add one.
- `models/` — the speech models you install, one folder per model.
- `audio/` — the recordings, only if that switch is on.

The first-run steps, including what to put in the `.env` file, are in
[RELEASE_README.md](RELEASE_README.md).

## Where your key is stored

Your key is saved in plain text in `providers.toml` in that data folder, or it
is read from a `.env` file, if you made one next to the program. Either way it is
a plain-text file on your own disk, and any program running as you can read
it. That is the trade the program makes on purpose: the file is yours, and
nothing in it is hidden.

The key goes only to the base URL of the profile you use. The full key is
never printed by the program, and it is never written to the export. The
interface shows the last four characters of the key, so you can tell two keys
apart, and nothing more.

A provider profile needs four settings: `TUTOR_LLM_PROTOCOL`,
`TUTOR_LLM_BASE_URL`, `TUTOR_LLM_MODEL` and `TUTOR_LLM_API_KEY`. The template
for them is `.env.example`, which ships with empty values.

## Outbound hosts

There are two kinds of outbound request, and two different sets of rules.

**Talking to the AI provider.** Every provider request goes through one
allowlist, and the allowlist holds the `host:port` of the provider profile you
are using, and nothing else. A request to any other host is refused before a
socket is opened, and so is a redirect to a host that is not on the list. The
scheme is checked as well: HTTPS is required. Plain HTTP is allowed only for
the loopback address, so that a provider running on this computer can be used.
The client does not use the system's proxy settings, so there is no second
destination outside the allowlist.

**Downloading a model.** This is a separate path with its own client, so the
provider allowlist above does not govern it. The model manifest names
`github.com` and `huggingface.co` as the hosts a download starts from. What
that path enforces is the scheme and the credentials: every URL and every
redirect must be HTTPS, plain HTTP is allowed only for the loopback address,
and a URL that carries credentials is refused. It does not check the host, so
a redirect may reach another HTTPS host.

A download starts only when you press the button under the licences. An entry of
the manifest that is a `candidate` has an empty file list, and it is refused
before any request is made.

Lumingo opens no port. The window and the learning engine are one program, so
nothing on your network or in your browser can talk to it.

The engine keeps the last `50` requests and responses in the program's memory.
A body is cut at `16 KiB`, headers are not stored, and every body is scrubbed of
the key before it is stored. This record is not written to disk, it is not part
of the export, and this version of the app has no screen that shows it.

## What is not yet proven

- **No packet capture of a full session has been done.** That is the owner's
  step: one capture with a provider configured and one during setup. Until it
  is done, the host list
  above comes from reading the code, not from watching traffic go out.
- **The record of requests is proven only in tests.** They show that it keeps
  the newest entries, cuts a long body and removes the key from both the
  request and the response. Nothing yet shows it filled by a real session.
- **The release workflow has not run yet.** What has been opened, and on which
  system, is in [LIMITATIONS.md](LIMITATIONS.md).
