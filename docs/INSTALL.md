# Installing Lumingo

This guide covers packaged desktop builds for Windows, macOS and Linux.
Public packages, when available, appear in
[GitHub Releases](https://github.com/zdnemz/lumingo/releases). Development packages
are attached to successful [release workflow runs](https://github.com/zdnemz/lumingo/actions/workflows/release.yml).
Use the zip for your platform. To build instead, see [Get started](../README.md#get-started).

If you want to know first what this build can and cannot do, read
[LIMITATIONS.md](LIMITATIONS.md).

## What you need

Replace `1.0.0` in the examples with the version on your zip.

| Your computer | Example package |
|---|---|
| Windows 11, 64-bit | `lumingo-1.0.0-windows-x64.zip` |
| macOS 12 or newer, Apple chip or Intel chip | `lumingo-1.0.0-macos-universal.zip` |
| 64-bit Linux as new as Ubuntu 24.04, with a Vulkan driver | `lumingo-1.0.0-linux-x64.zip` |

- About 8 GB of RAM.
- For chat and for checked writing only: an internet connection and an API key
  from an AI service that speaks the OpenAI-compatible or the
  Anthropic-compatible message format. Lessons work without either.

An API key is a long string of characters that a service gives you when you
sign up. Its use is charged to your account, so treat it like a password. Some
services give a free allowance; what is free, and for how long, is set by the
service, not by Lumingo.

The program writes its own data to `%LOCALAPPDATA%\Lumingo` on Windows,
`~/Library/Application Support/Lumingo` on macOS and `~/.local/share/lumingo` on
Linux.

## Unpack the zip

Unpack the zip before you do anything else: do not run the program from inside
it. On Windows and Linux it holds:

- `lumingo.exe`, or `lumingo` on Linux: the program itself.
- `curriculum/units` and `curriculum/catalogs`: the lessons.
- `models/manifest.toml`: the list of speech models the program may download.
- `.env.example`: a template for people who prefer to set the AI service in a
  file. You do not need it to start.
- `README.md`: the short guide that ships with the program.
- `LICENSE` and `LICENSE-CONTENT`: the licences of the code and of the lessons.
- `NOTICE`: the notices that have to travel with the program.

On macOS it holds `Lumingo.app`, which has the same files inside, and
`README.md`.

## Check the files

On the release page there is also a file called `checksums.txt`. It holds one
line per zip, with the SHA-256 sum of that zip and its name. To compare, run the
command for your system in the folder of the download:

```sh
Get-FileHash -Algorithm SHA256 lumingo-1.0.0-windows-x64.zip   # Windows, in PowerShell
shasum -a 256 lumingo-1.0.0-macos-universal.zip                # macOS
sha256sum lumingo-1.0.0-linux-x64.zip                          # Linux
```

A mismatch means the file on your disk is not the file that was published. Do
not run the program: download the zip again, and if the sums still do not match,
do not use it.

## Start the program

**Windows.** Double-click `lumingo.exe`. The first time, Windows may show a blue
SmartScreen warning. Choose "More info", then "Run anyway".

**macOS.** Move `Lumingo.app` to your Applications folder and open it. The first
time, macOS refuses. Close the message, open System Settings, then Privacy &
Security, scroll down and choose "Open Anyway" next to Lumingo.

**Linux.** Open a terminal in the unpacked folder and run `./lumingo`. If a
library is missing, `README.md` in the zip names the packages.

The warnings come because this build is **unsigned**: neither Microsoft nor Apple
can tell you who published it. They do not say that something is wrong with the
program; the sum above tells you whether your file is the one that was published.

To stop Lumingo, close its window.

## Connect an AI

You can skip this until you want to chat or have a text checked. Lumingo shows
the steps the first time a feature needs an AI, and they are also in Settings:
choose a service, paste its key, and test the connection.

The key is saved in plain text in a file on your own computer. Lumingo sends it
only to the service you chose. What else leaves your computer, and what does
not, is in [PRIVACY.md](PRIVACY.md).

On Windows and Linux there is a second way, for people who keep such settings in
files. Copy `.env.example` to `.env` in the folder of the program and fill in
four settings:

- `TUTOR_LLM_PROTOCOL`: `openai_chat` or `anthropic_messages`.
- `TUTOR_LLM_BASE_URL`: the address of the service.
- `TUTOR_LLM_MODEL`: the name of one model that the service offers.
- `TUTOR_LLM_API_KEY`: your key.

## What is not in this build

Three things are missing. They are known limits of this release, not a broken
download:

- **Most of the course.** The zip holds the units that are written so far, and
  the project's owner has not reviewed them yet.
- **No speech models.** To listen and speak, the program needs three models of
  about 307 MB together. Get them in Settings, then Voice. The program shows their
  licences first, and every address and every redirect has to be `https`.
- **No signature.** That is why Windows and macOS show a warning.

The full list is in [LIMITATIONS.md](LIMITATIONS.md).
