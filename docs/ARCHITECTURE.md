# Architecture

Quillstead is a [Tauri 2](https://v2.tauri.app/) program: a Rust half that owns the data, and a React half in the system's web view that draws it. The interface has no permission to touch files. It calls about sixty Rust commands, and each checks its input.

## Folders

| Folder | Holds |
|---|---|
| `src-tauri/src/core` | Pure logic without files, windows or Tauri: the scene format, importers and exporters, Continuity, comparing texts, themes |
| `src-tauri/src/db` | The book file, undo for its structure, backups, and what the program remembers |
| `src-tauri/src/engine` | Page setting with Typst, reading files for import, the sample book |
| `src-tauri/src/platform` | Everything that differs between systems: spelling, voices, window buttons |
| `src-tauri/src/commands` | What the interface may ask for |
| `src/app` | Store, commands with their shortcuts, actions |
| `src/features` | One folder for each part of the screen |
| `src/lib/system.ts` | The interface's only place that knows which system it runs on |
| `e2e`, `src-tauri/tests` | Tests against the running program, and tests for crashes and hostile files |
| `tools` | Scripts for checks, measurements, fonts, notices and pictures |

## A book is one SQLite file

- `nodes` holds parts, chapters, scenes and notes in order. A scene's text is ProseMirror JSON, with plain text beside it for searching.
- Other tables hold the cast, links, snapshots, sittings, the cover and settings of the book.
- It uses SQLite's TRUNCATE journal with full synchronisation instead of WAL, so a book is always one file that can be copied.
- A file is refused if it lacks the program's mark, fails the integrity check, or contains triggers, views or virtual tables.

## Saving

`src/features/editor/desk.ts` keeps the open scenes. A change is written a quarter of a second after the last key, and at least every 0.9 seconds. Rust checks the text, writes it in one transaction and answers once the drive has confirmed it. Only then does the status say "Saved". Each scene carries a revision number, so an old copy can never silently replace a newer one. If saving fails, the scene goes to a recovery file and saving is tried again.

`src-tauri/tests/crash.rs` kills a writing process again and again and checks that every confirmed save is there.

## A long manuscript stays fast

Only the scenes near the screen have an editor. The rest are measured boxes, so a book of 320,000 words has about as many elements on the page as a short story.

## Continuity

`src-tauri/src/core/continuity` works in four steps:

1. `words.rs` cuts the text into sentences and words, and knows the closed lists: colours, body parts, family words, months.
2. `names.rs` finds names and their short forms.
3. `read.rs` turns plain statements into facts, such as *Mary, eyes, blue*, each with its place.
4. `find.rs` compares the facts and reports what cannot both be true, with a mark when it is less certain.

There is no model and no network. When it is not sure, it should stay silent: false alarms cost the writer more than a missed slip.

## An editor's copy

`returned.rs` lines up the paragraphs of the Word file with the paragraphs of the book, scene by scene. Then it compares each pair word by word and writes the differences as revision marks. Tracked changes and comments are taken over with their author. Text written after the file was sent stays.

## Books

`theme.rs` describes each design once. `out_epub.rs` turns that into a style sheet, `out_typst.rs` into Typst source. Typst runs inside the program and is given no access to files or the network. The preview and the PDF come from the same set pages.

## Other systems

Only Windows is supported. The code for macOS and Linux behind `cfg`, and in `src/lib/system.ts`, is a start for whoever wants to port it. It has never been compiled there.
