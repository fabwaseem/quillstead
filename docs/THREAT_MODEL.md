# Threat model

To report a problem, see [SECURITY.md](../SECURITY.md). This page says what the app holds, who might attack it and what stands in the way. Nobody has audited or certified it.

## What is worth protecting

| Thing | Where it is |
|---|---|
| The manuscript, notes, snapshots, writing record | One `.quillstead` file per book, by default in the Documents folder. Not encrypted |
| Backups, and copies of a scene that could not be saved | The [settings folder](INSTALL.md#where-your-things-are), or a folder the writer chose. Not encrypted |
| The contact address for the manuscript's title page | In the book file |

There is no account, password or token. The app makes no network connection by itself.

## Who could attack, and through what

| Attacker | Way in | What stands in the way |
|---|---|---|
| Someone who sends a hostile manuscript | DOCX, RTF, Markdown, text or Scrivener import, or an "editor's copy" | Read in Rust. Files stop at 200 MB, unpacked parts at 300 MB, nesting at 2,000 levels. XML entities are never followed. Pictures, macros and links are not taken over. A Scrivener project can only name files inside itself |
| Someone who sends a hostile book file | Opening a `.quillstead` file | It must carry the app's mark and pass a full integrity check. Files with triggers, views or virtual tables are refused. Every scene is checked against the allowed structure before it is shown |
| Text that tries to become code | Titles, scenes, comments | React and ProseMirror insert text, never HTML. Exports escape for XML and for the page setter, which has no file or network access. The content policy allows only the app's own scripts |
| A page that got control of the interface anyway | Calls into Rust | No file system, shell or network permission is granted. Paths must be absolute, without `..` or control characters. The interface could still name any file the user may open |
| Someone at the same user account | The files above | Not defended. The accounts of the system are the boundary |
| A fake installer | Download | Releases come from GitHub with checksums. The files are not signed. The app never updates itself |

## Checked by tests

- `src-tauri/tests/hostile.rs`: a 600 MB document packed into under 4 MB, 200,000 nested paragraphs, 300,000 nested RTF groups, entities that multiply or read `win.ini`, a Scrivener project that points outside itself, scripts in Markdown, a book file with a trigger, 600 randomly damaged files, paths and titles that try to escape.
- `text_cannot_become_code`: text that looks like page-setting code is printed as text.
- `tests/crash.rs`: a killed process, a full disk and a damaged file.

## Known limits

- Inline styles are allowed by the content policy, which the interface library needs. Inline scripts are not.
- Books and backups are not encrypted. Use the disk encryption of your system.
- A path may point at a network share if the user chooses one in the file window.
- On Windows, spelling and reading aloud use Windows itself; what it does with the text is outside the app. Only voices installed on the computer are used.
