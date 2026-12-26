# Contributing to Streets of Prague

Thanks for wanting to help. Bug reports, ideas and code are all welcome.

## Reporting a problem

Open an issue on GitHub with the game version, platform, location in Prague,
what happened and what you expected. Include steps to reproduce it.

## Running and testing

Follow the [native setup](README.md#running-it-yourself). The game lives in
`rust/crates/`, the WebAssembly host in `rust/browser/` and the map pipeline in
`pipeline/`. The [handbook](docs/handbook.md) covers the tooling.

Run `cargo check --locked -p sop-native` in `rust/` and the tests for the crates
you changed. Run `npm test` from the root for Python pipeline changes (requires
[uv](https://docs.astral.sh/uv/)). For visual changes, include before and after
screenshots at normal overhead zoom and pedestrian eye height.

## Sending a change

- Keep a pull request to one change, and say what a player will notice.
- Commit titles follow the project's style: the part of the game, then what changed,
  such as `Trams: leave a moving tram at once`. The body can say why.
- Anything you add from outside (a sound, a texture, a model) must allow commercial
  use (CC0 and CC BY are fine; nothing non-commercial). Record where it came from,
  its author and its licence in `public/audio/SOURCES.md` or `assets/SOURCES.md`.
- The map is made from open data (OpenStreetMap and IPR Praha). Prefer what the data
  says to hand-placed scenery, and say in the pull request where something is a
  guess.

By sending a contribution you agree that it is released under the project's licence,
the [GNU AGPL v3.0](LICENSE).
