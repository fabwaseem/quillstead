# Privacy

**Quillstead makes no network connections by itself.** It has no telemetry, account, licence check, crash report or update check.

| What | Where it goes |
|---|---|
| Your books, notes, snapshots and writing record | One `.quillstead` file for each book, where you put it |
| Backups, settings, the list of recent books | The settings folder on your computer ([where it is](INSTALL.md#where-your-things-are)) |
| A log of the current run | The same folder. It is replaced at each start and never sent |
| The contact details you enter for a manuscript's title page | The book file, and the manuscripts you export |

## When a connection can happen

- A link in the About screen opens your browser when you click it.
- The Windows installer downloads Microsoft's WebView2 if your PC does not have it.
- If you keep books or backups in a synced folder, that service copies them.

Spell checking and reading aloud are done by Windows. Quillstead uses only the dictionaries and voices installed on your computer; what Windows itself does is up to its own settings.

## Good to know

- Books and backups are **not encrypted**. Anyone who can use your account can read them.
- Exports carry the title and author you entered, and the name "Quillstead" as the program that made them.
- **Settings, Your data** exports everything as ordinary files.
