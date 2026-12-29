# Releasing Lumingo: the owner's steps

`.github/workflows/release.yml` builds the app for Windows, macOS and Linux and
makes one zip for each. Before a zip is uploaded, the workflow unpacks it on its
own system, opens the program, and checks that it stays open and finds every
lesson. All three builds passed on 30 December 2026. No release has been made yet.

## Try the builds without a release

Push to `development` with a change to the workflow, to
`scripts/package-release.mjs`, to `scripts/sherpa-lib.mjs` or to
`apps/desktop/Info.plist`. Once the workflow is on `main`, the Actions tab also has
a "Run workflow" button for it.

The three zips are at the bottom of the run's page, under Artifacts. Nothing is
published. GitHub deletes them after 90 days.

## Release a version

1. Read [RELEASE_NOTES.md](RELEASE_NOTES.md): it becomes the text of the release,
   and it names the version.
2. Tag the commit and push the tag:

   ```sh
   git tag -a v1.0.0 -m "Lumingo v1.0.0"
   git push origin v1.0.0
   ```

3. Wait for the `release` run in the Actions tab. It ends with a **draft** release
   that holds the three zips and `checksums.txt`. Only you can see it.
4. Download the zips from the draft and walk through [INSTALL.md](INSTALL.md) on a
   computer that has never had Lumingo: the first start, one whole unit, an AI
   connection, the three models, the microphone, a talk with Lumi. Write down what
   confused you, and what you did not try.
5. Choose "Publish release". From then on everybody can download it.

## If a run fails

- **The zip is over 100 MB.** `lto = "thin"` in the release profile of the root
  `Cargo.toml` makes the program smaller. It also changes what the benchmarks
  measure.
- **"The program closed by itself."** Its own words are in the log, right above.
  The runners have no graphics card, so check first whether a window can open
  there at all.
- **The tag was wrong.** While nothing is published: delete the draft, then
  `git tag -d v1.0.0` and `git push origin :v1.0.0`, and tag again.
