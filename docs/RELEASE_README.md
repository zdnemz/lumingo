# Lumingo

Lumingo is an English practice program that runs on your own computer, in its
own window.

Unpack the zip into a folder first. Do not run the program from inside the zip.
To stop the program, close its window.

## Windows 11

Double-click `lumingo.exe`.

Windows may show a blue SmartScreen warning the first time. This program is
unsigned, so Windows cannot check who published it. Choose "More info" and then
"Run anyway".

## macOS 12 or newer

Move `Lumingo.app` to your Applications folder and open it. It runs on Macs with
an Apple chip and with an Intel chip.

The first time, macOS refuses to open it, because the program carries no
signature from Apple. Close the message, open System Settings, then Privacy &
Security, scroll down and choose "Open Anyway" next to Lumingo.

macOS asks for the microphone when you first practise speaking.

## Linux

You need a 64-bit system as new as Ubuntu 24.04, with a Vulkan driver. Open a
terminal in the unpacked folder and run:

```sh
./lumingo
```

If it says that a library is missing, install these (the names are from Ubuntu
24.04):

```sh
sudo apt install libasound2t64 libfontconfig1 libssl3t64 libxkbcommon-x11-0 mesa-vulkan-drivers
```

## Connecting an AI

Lessons work without an AI. To chat, or to have your writing checked, you need
a key from an AI service that you choose and pay for yourself. Lumingo shows the
steps the first time a feature needs it, and they are also in Settings.

What you type while you practise with an AI goes to that service, together with
the lesson it belongs to. Your key goes there too, and nowhere else.

On Windows and Linux, people who prefer a settings file can copy `.env.example`
to `.env` next to the program and fill in the four values.

## What is not in this zip

- **All the lessons.** The course is still being written. This zip holds the
  lessons that exist so far, and nobody has reviewed them for the last time yet.
- **The speech models.** Listening and speaking need three models of
  about 307 MB together. Get them in the program: Settings, then Voice.
- **A signature.** That is why Windows and macOS warn you the first time.

## Where your data lives

Everything is stored on this computer, in one folder:

- Windows: `%LOCALAPPDATA%\Lumingo`
- macOS: `~/Library/Application Support/Lumingo`
- Linux: `~/.local/share/lumingo`

It holds `lumingo.sqlite` (your history, your answers and your settings) and, if
you connect an AI inside the program, `providers.toml` with the key in plain
text.

To remove all of it, close the program and delete that folder. If you made a
`.env` file, delete that too.
