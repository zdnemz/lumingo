# Intent: Lumingo as a native desktop app

Confirmed by the owner on 2026-12-28, after an interview. This file records what
was agreed. It is not a specification or a task list.

## What is wanted

- **Outcome:** Lumingo becomes one native desktop app (GPUI, Rust) that opens
  with a double click. Every screen is redesigned, the tutor can listen and
  speak, and the app holds 180 units from A1 to C2.
- **Users:** ordinary learners without a technical background first, people
  judging the owner's work second.
- **Why now:** the engine is mature, but the look and the way the app is used
  are not ready to show to other people.
- **Success:** someone without technical knowledge opens the app and finishes a
  first lesson without help and without an API key. The guide for connecting an
  AI provider appears only when a feature needs one.
- **Constraints:** Windows 11, 8 GB of RAM, no dedicated GPU. Voice stays on the
  device. The owner tests voice on Windows and reviews the lessons under the
  sampling plan in the curriculum specification.
- **Out of scope:** a browser version, accounts, a server run by the project,
  phones, macOS, a local language model, and rewriting the engine from scratch.

## Design direction

- Calm and focused: one task per screen, generous space, large readable text.
- Neutral colours with one lantern-yellow accent. Light and dark themes.
- The pixel-art theme is dropped and Lumi is redrawn. This replaces the visual
  part of ADR-024.
- Lumi's light marks practice progress. It never stands for a CEFR level, so
  level estimates stay honest.

## Agreed consequences

1. "Refactor all the code" means: the interface is rewritten, and the engine is
   tidied only where the new interface touches it. Existing engine tests keep
   passing.
2. `apps/web` and `apps/server` are deleted, with the browser tests. The owner
   chose to do it before voice, so for a while the app cannot listen or speak.
   `bench soak` and `bench e2e` drive the engine directly instead.
3. Streaks, sparks and the wardrobe are merged into Lumi's light. Existing rows
   in the database are not deleted.

## Order of work

1. Design tokens, then two runnable screens (home and one lesson) for the owner
   to judge. Done.
2. The remaining screens, removal of the web interface and the server, and a
   window that is laid out as a desktop app rather than as a web page. Done.
3. Voice, tested by the owner on Windows. The owner chose to keep the Apache-2.0
   licence, so the speech library is built without espeak-ng. The screens are
   built, and the real library and models work on Linux and Windows, and
   the app downloads the three models itself. Left for the owner: try the
   microphone and talk with Lumi.
4. The 180 units.

The public release waits for all four.
