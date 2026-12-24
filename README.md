<p align="center"><img src="assets/logo.svg" width="112" alt="Quillstead logo: a candle on a bound book"></p>
<h1 align="center">Quillstead</h1>
<p align="center">Write a novel, keep every word on your own computer, and turn it into a finished book.</p>
<p align="center">
  <a href="https://github.com/fabwaseem/quillstead/actions/workflows/ci.yml"><img src="https://github.com/fabwaseem/quillstead/actions/workflows/ci.yml/badge.svg" alt="CI status"></a>
  <a href="https://github.com/fabwaseem/quillstead/releases"><img src="https://img.shields.io/github/v/release/fabwaseem/quillstead?include_prereleases&label=release" alt="Latest release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/licence-AGPL--3.0--only-47562f" alt="Licence: AGPL-3.0-only"></a>
</p>

![The corkboard: the binder on the left is drawn as a bound book, with one card for each scene beside it](docs/screenshots/corkboard.png)

## Why it exists

A half-written novel usually lives in a program that is either too plain for a book or too large to learn. When an editor sends back a Word file, the changes have to be copied by hand. And whether the heroine's eyes stay the same colour is up to your memory.

Quillstead is a quiet place to write that also does those jobs. It works without an account, without a network and without AI. A book is one file that belongs to you.

## What it does

**Writes.** Chapters and scenes in a binder, a corkboard and an outline of the same book. Footnotes, comments, revision marks, snapshots, find and replace across the book, focus mode. Your words are saved within a second of a pause.

**Reads your book for contradictions.** Continuity goes through every sentence and lists what does not agree: eye and hair colours, wounds, ages, family, dates, people who vanish, two spellings of a name. Each finding shows the sentences it came from. It follows fixed rules, runs on your computer, and reads English only.

![Continuity: a character's eyes are brown in the notes but blue in three sentences of the text](docs/screenshots/continuity.png)

**Takes an editor's Word file back.** Send the manuscript as DOCX. When it returns, the changes appear as revision marks in the right scenes, even in scenes you have rewritten since.

**Makes the book.** Eight designs, front and back matter, EPUB 3 for e-book shops, print-ready PDF at common trim sizes, and a standard manuscript for agents.

![Make the book: designs on the left, the set pages in the middle, the formats on the right](docs/screenshots/book.png)

**Keeps track, without scolding.** Characters, places and threads with every scene they appear in, a timeline, word goals and a record of your evenings.

It imports DOCX, Markdown, RTF, plain text and Scrivener projects, and exports everything as ordinary files.

## Download

Version 0.1.0 is a first release. It has been tested by automated tools rather than by many people, so keep a copy of anything you import.

Get `Quillstead_0.1.0_x64-setup.exe` for 64-bit Windows 10 and 11 from the [releases page](https://github.com/fabwaseem/quillstead/releases).

The file is not signed, so Windows warns you before the first start. [Installing](docs/INSTALL.md) explains what to click and how to check the download.

macOS and Linux are not supported yet; contributions are welcome. Some of the code for them is written, but it has never been compiled there.

## First steps

1. Start Quillstead and choose **Look around in a sample**, or **Import a manuscript**.
2. Press <kbd>Ctrl</kbd>+<kbd>5</kbd> for Continuity and add the names it found to your cast.
3. Press <kbd>Ctrl</kbd>+<kbd>7</kbd> to see the book as pages.

The [user guide](docs/USER_GUIDE.md) covers the rest.

## Privacy

Quillstead makes no network connections by itself: no telemetry, no account, no update check. Links in the About screen open your browser when you click them. Books and backups are not encrypted. More in [Privacy](docs/PRIVACY.md) and the [threat model](docs/THREAT_MODEL.md).

## Build it yourself

You need Node.js 22 or newer, pnpm, Rust 1.95 or newer and the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your system.

```sh
pnpm install
pnpm tauri dev      # run it
pnpm tauri build    # make an installer
```

[Development](docs/DEVELOPMENT.md) lists the tests, and [Architecture](docs/ARCHITECTURE.md) explains how the parts fit together.

## Contributing

Bug reports, ideas and code are welcome: see [CONTRIBUTING.md](CONTRIBUTING.md). Plans are in the [roadmap](ROADMAP.md), changes in the [changelog](CHANGELOG.md).

## Licence and author

Quillstead is free software under the [GNU Affero General Public License, version 3 only](LICENSE). The parts it is built on keep their own licences, listed in [THIRD-PARTY.md](THIRD-PARTY.md). The books you write with it are yours; the licence does not touch them.

Copyright © 2026 [Waseem Anjum](https://fabwaseem.com/).
