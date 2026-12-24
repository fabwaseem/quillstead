# Development

## Set up

Node.js 22 or newer, pnpm, Rust 1.95 or newer, and the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your system.

```sh
pnpm install
pnpm tauri dev
```

`QUILLSTEAD_DATA_DIR` makes the program use another folder for its settings, backups and new books. Use it, so that your own books stay out of the way while you work.

## Checks

| Command | Checks |
|---|---|
| `pnpm typecheck` | TypeScript |
| `pnpm lint` | Biome: format and lint |
| `pnpm test` | Unit tests of the interface |
| `node tools/headers.mjs` | The licence header in every source file. `--write` adds it |
| `cargo fmt --check` in `src-tauri` | Rust format |
| `cargo clippy --all-targets -- -D warnings` in `src-tauri` | Rust lint |
| `cargo build --example crash_writer`, then `cargo test`, in `src-tauri` | Unit tests, killed processes, a full disk, hostile files |

The test for a full disk and one test of real novels are described where they are. `real_novels` is ignored unless you ask for it, because it needs texts you download yourself.

## Checks with the running program

These drive the running program through WebView2's debugging port, 9344. The page server has to run first: `pnpm dev`.

| Command | Does |
|---|---|
| `powershell tools/checks.ps1` | All of the checks above in one go |
| `powershell tools/e2e.ps1` | End-to-end tests with an empty data folder |
| `node tools/kill_typing.mjs 6` | Ends the program in the middle of a word and counts what is missing |
| `node tools/a11y.mjs 1440 900 light` | axe-core on every screen, then a walk with the Tab key |
| `node tools/outputs.mjs` | Makes a hard book in all designs and has other programs judge the files |
| `node tools/typing.mjs <file> "<title>"` | Time from key to letter in a long book |
| `node tools/job.mjs` | One whole job, timed. It needs *A Study in Scarlet* and *The Sign of the Four*, both in the public domain, as one file `.fixtures/import/Two Cases.md` |
| `powershell tools/measure.ps1` | Start time and memory of the release program |
| `node tools/shots.mjs light` | Pictures of every screen |

`tools/restart.ps1` starts the program with the test port. The scripts stop only the copy built in this folder.

`outputs.mjs` needs Java with [EPUBCheck](https://github.com/w3c/epubcheck) 5.4.0 in `.fixtures/epubcheck`, .NET with the Open XML SDK, and Python with Pillow and PyMuPDF. None of these are part of Quillstead.

## Changing things

- **A dependency:** run `python tools/notices.py` to write `THIRD-PARTY.md` again. It stops at a licence it does not know. Everything has to be compatible with AGPL-3.0.
- **A book font:** edit `tools/fonts.mjs` and run it. Fonts have to be under the SIL Open Font License.
- **The book file:** add a migration at the end of the list in `src-tauri/src/db/project.rs`. Never change an old one.
- **Something only one system can do:** put it in `src-tauri/src/platform` and `src/lib/system.ts`.
- **The look:** read [DESIGN.md](../DESIGN.md) first.

## Texts in tests

The test manuscripts are made by `tools/make_fixtures.py` and are original. The sample book is made by `tools/make_sample.py` from the public domain text of *The Secret Garden*, which the script expects in `.fixtures/texts/garden.txt`. The synopses, notes and dates were written for Quillstead.

## Version numbers

The version is in `package.json`, `src-tauri/Cargo.toml` and `src-tauri/tauri.conf.json`. Keep the three the same.
