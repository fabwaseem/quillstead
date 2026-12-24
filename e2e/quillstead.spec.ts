// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { execFileSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import { type Browser, expect, type Page, test } from "@playwright/test";
import { answer, attach, call, given, newBook, out, sample, saved, shelf, text } from "./app";

let browser: Browser;
let page: Page;
const errors: string[] = [];
test.beforeAll(async () => {
  ({ browser, page } = await attach());
  page.on("pageerror", (e) => errors.push(e.message));
});
test.afterAll(async () => {
  await shelf(page);
  await browser.close();
});
const menu = (name: string | RegExp) => page.getByRole("menuitem", { name }).or(page.getByRole("menuitemcheckbox", { name })).first();
const row = (name: string) => page.getByRole("treeitem", { name: new RegExp(name) }).first();

test("a new writer gets from nothing to saved words", async () => {
  await newBook(page, "The Test House");
  await page.keyboard.type('"Come in," she said -- "don\'t wait..."');
  await expect.poll(() => text(page)).toBe("“Come in,” she said — “don’t wait…”");
  await saved(page);
  await page.keyboard.press("Enter");
  await page.keyboard.type("He came in.");
  await expect(page.locator("footer")).toContainText("Book: 9 words");
  await shelf(page);
  await page.getByRole("button", { name: "Open The Test House" }).click();
  await expect.poll(() => text(page)).toContain("He came in.");
});

test("formatting, scene breaks and undo", async () => {
  await newBook(page, "Marks");
  await page.keyboard.type("plain ");
  await page.keyboard.press("Control+i");
  await page.keyboard.type("slanted");
  await page.keyboard.press("Control+i");
  await page.keyboard.press("Control+b");
  await page.keyboard.type(" heavy");
  await page.keyboard.press("Control+b");
  await expect(page.locator(".ProseMirror em")).toHaveText("slanted");
  await expect(page.locator(".ProseMirror strong")).toHaveText(" heavy");
  await page.keyboard.press("Enter");
  await page.keyboard.type("*** ");
  await page.keyboard.type("After the break.");
  await expect(page.locator(".ProseMirror hr")).toHaveCount(1);
  await page.keyboard.press("Control+Shift+Enter");
  await page.locator(".ProseMirror").nth(1).click();
  await page.keyboard.type("Chapter two begins.");
  await page.keyboard.press("Control+z");
  await expect(page.locator(".ProseMirror").nth(1)).not.toContainText("Chapter two begins.");
  await page.keyboard.press("Control+y");
  await expect(page.locator(".ProseMirror").nth(1)).toContainText("Chapter two begins.");
});

test("comments, footnotes and suggested changes", async () => {
  await newBook(page, "Remarks");
  await page.keyboard.type("The old house stood alone.");
  await page.keyboard.press("Control+Shift+ArrowLeft");
  await page.keyboard.press("Control+Shift+m");
  await page.getByRole("textbox", { name: "Comment" }).first().fill("Too lonely?");
  await expect(page.locator("[data-remark]").first()).toBeVisible();
  await page.locator(".ProseMirror p").first().click();
  await page.keyboard.press("End");
  await page.getByRole("button", { name: "Insert and more" }).click();
  await menu(/^Footnote/).click();
  await page.getByPlaceholder(/The note itself/).fill("Built in 1820.");
  await expect(page.locator("[data-note]")).toHaveCount(1);
  await page.locator(".ProseMirror p").first().click();
  await page.keyboard.press("Home");
  await page.waitForTimeout(150);
  await page.getByRole("button", { name: "Revision marks" }).first().click();
  await page.keyboard.type("Once, ");
  await expect(page.locator(".ProseMirror ins")).toHaveText("Once, ");
  await page.keyboard.press("Delete");
  await expect(page.locator(".ProseMirror del")).toHaveText("T");
  await page.getByRole("button", { name: "Accept all" }).click();
  await expect.poll(() => text(page)).toMatch(/^Once, he old/);
  await page.getByRole("button", { name: "Revision marks" }).first().click();
  await saved(page);
});

test("the binder: add, rename, move, trash, undo, drag", async () => {
  await newBook(page, "Binder");
  await page.keyboard.type("Scene one text.");
  await page.keyboard.press("Control+Enter");
  await expect(page.locator(".ProseMirror")).toHaveCount(2);
  await page.keyboard.type("Scene two text.");
  await saved(page);
  const scenes = page.locator('[data-tree="book"] [data-node]').filter({ hasText: /scene/i });
  await scenes.nth(1).click();
  await page.keyboard.press("F2");
  await page.getByLabel("New name").fill("The second scene");
  await page.keyboard.press("Enter");
  await expect(row("The second scene")).toBeVisible();
  await page.keyboard.press("Alt+ArrowUp");
  await expect.poll(() => text(page, 0)).toBe("Scene two text.");
  await page.keyboard.press("Control+Alt+z");
  await expect.poll(() => text(page, 0)).toBe("Scene one text.");
  // By mouse: drag the second scene above the first.
  const a = (await row("The second scene").boundingBox())!;
  const b = (await scenes.nth(0).boundingBox())!;
  await page.mouse.move(a.x + 60, a.y + a.height / 2);
  await page.mouse.down();
  await page.mouse.move(b.x + 60, b.y + 14, { steps: 6 });
  await page.mouse.move(b.x + 60, b.y + 2, { steps: 3 });
  await page.mouse.up();
  await expect.poll(() => text(page, 0)).toBe("Scene two text.");
  await row("The second scene").click();
  await page.keyboard.press("Delete");
  const trash = page.getByRole("region", { name: "Trash" });
  await trash.getByRole("button", { name: /Trash/ }).first().click();
  await expect(trash).toContainText("The second scene");
  await expect(page.locator(".ProseMirror")).toHaveCount(1);
  await page.keyboard.press("Control+Alt+z");
  await expect(page.locator(".ProseMirror")).toHaveCount(2);
});

test("split and join keep every word", async () => {
  await newBook(page, "Split");
  await page.keyboard.type("First half.");
  await page.keyboard.press("Enter");
  await page.keyboard.type("Second half.");
  await page.keyboard.press("Home");
  await page.keyboard.press("Control+Alt+Enter");
  await expect(page.locator(".ProseMirror")).toHaveCount(2);
  await expect.poll(() => text(page, 1)).toBe("Second half.");
  await page.locator(".ProseMirror").nth(1).click();
  await page.keyboard.press("Control+Alt+j");
  await expect(page.locator(".ProseMirror")).toHaveCount(1);
  await expect.poll(() => text(page)).toMatch(/First half\.\s+Second half\./);
});

test("corkboard and outline change the same book", async () => {
  await sample(page);
  await page.keyboard.press("Control+2");
  const card = page.locator("[data-card]").first();
  await card.getByLabel("What happens").fill("A new synopsis for the test.");
  await page.keyboard.press("Tab");
  await page.keyboard.press("Control+3");
  await expect
    .poll(() =>
      page
        .locator("[data-outline]")
        .getByLabel(/Synopsis/)
        .evaluateAll((l) => l.map((x) => (x as HTMLInputElement).value)),
    )
    .toContain("A new synopsis for the test.");
  await page.getByRole("tab", { name: "Notes" }).click();
  await page
    .locator("[data-outline]")
    .getByLabel(/Story date/)
    .first()
    .fill("1905-05-01");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("complementary", { name: "Side panel" }).getByLabel("Story date")).toHaveValue("1905-05-01");
  // Cards move by drag and drop.
  await page.keyboard.press("Control+2");
  const ids = () => page.locator("[data-card]").evaluateAll((l) => l.slice(0, 2).map((x) => (x as HTMLElement).dataset.card));
  const before = await ids();
  const [a, b] = [(await page.locator("[data-card]").nth(1).boundingBox())!, (await card.boundingBox())!];
  await page.mouse.move(a.x + a.width / 2, a.y + a.height - 40);
  await page.mouse.down();
  await page.mouse.move(b.x + 30, b.y + 90, { steps: 8 });
  await page.mouse.move(b.x + 12, b.y + 90, { steps: 3 });
  await page.mouse.up();
  await expect.poll(ids).toEqual([before[1], before[0]]);
  await page.keyboard.press("Control+Alt+z");
  await expect.poll(ids).toEqual(before);
});

test("cast finds names by itself and shows where they are", async () => {
  await newBook(page, "Cast");
  await page.keyboard.type("Orla met Bram at the mill. Bram laughed.");
  await saved(page);
  await page.keyboard.press("Control+4");
  await page
    .getByRole("button", { name: "Add", exact: true })
    .or(page.getByRole("button", { name: /character/i }))
    .first()
    .click();
  if (await menu(/character/i).count()) await menu(/character/i).click();
  await page.locator("[data-cast-name]").fill("Bram");
  await page.keyboard.press("Tab");
  await expect(page.getByText(/named 2 times|named twice/)).toBeVisible();
  await page.keyboard.press("Control+1");
  await page.getByRole("tab", { name: "Checks" }).click();
  await page.getByRole("switch", { name: /Mark names in the text/ }).click();
  await page.getByRole("tab", { name: "Notes" }).click();
  await expect(page.locator(".ProseMirror [data-entity]")).toHaveCount(2);
  await expect(page.getByRole("complementary", { name: "Side panel" })).toContainText("Bram");
});

test("find and replace across the book, with undo", async () => {
  await newBook(page, "Find");
  await page.keyboard.type("Red door. Red roof.");
  await page.keyboard.press("Control+Enter");
  await expect(page.locator(".ProseMirror")).toHaveCount(2);
  await page.keyboard.type("The redder red.");
  await saved(page);
  await page.keyboard.press("Control+f");
  await page.getByLabel("Find", { exact: true }).fill("red");
  await page.getByRole("button", { name: "Find the whole word only" }).click();
  await expect(page.getByRole("region", { name: "Find in the book" })).toContainText("3");
  await page.getByLabel("Replace with").fill("blue");
  await page.getByRole("button", { name: /Replace all/ }).click();
  await expect.poll(() => text(page, 1)).toBe("The redder blue.");
  await page.keyboard.press("Escape");
  await page.keyboard.press("Control+Alt+z");
  await expect.poll(() => text(page, 1)).toBe("The redder red.");
  await expect.poll(() => text(page, 0)).toBe("Red door. Red roof.");
});

test("snapshots compare in words and restore", async () => {
  await newBook(page, "Snapshots");
  await page.keyboard.type("The moon rose over the quiet hill.");
  await page.keyboard.press("Control+Shift+s");
  await page.keyboard.press("End");
  for (let i = 0; i < 5; i++) await page.keyboard.press("Backspace");
  await page.keyboard.type("harbour.");
  await saved(page);
  await page.getByRole("tab", { name: "Snapshots" }).click();
  // Kept as it was when the keys were pressed, not as it was once the saving had caught up.
  await expect(page.getByRole("button", { name: "Compare" })).toHaveCount(1);
  await page.getByRole("button", { name: "Compare" }).first().click();
  const d = page.getByRole("dialog");
  await expect(d.locator("ins")).toContainText("harbour");
  await expect(d.locator("del")).toContainText("hill");
  await page.keyboard.press("Escape");
  await page.getByRole("button", { name: "Restore" }).first().click();
  const go = page.getByRole("dialog").getByRole("button", { name: /Restore/ });
  if (await go.count()) await go.click();
  await expect.poll(() => text(page)).toBe("The moon rose over the quiet hill.");
});

test("backups: make, look inside, go back", async () => {
  await newBook(page, "Backups");
  await page.keyboard.type("Before.");
  await saved(page);
  await call(page, "backup_now", { reason: "manual" });
  await page.keyboard.type(" After.");
  await saved(page);
  await page.keyboard.press("Control+k");
  await page
    .getByRole("combobox", { name: "Search" })
    .or(page.getByRole("textbox", { name: "Search" }))
    .first()
    .fill("backups");
  await page.keyboard.press("Enter");
  await page
    .getByRole("dialog")
    .getByRole("button", { name: /Made by you/ })
    .first()
    .click();
  await page.getByRole("button", { name: "Go back to this backup" }).click();
  await page.getByRole("button", { name: "Go back", exact: true }).click();
  await expect.poll(() => text(page)).toBe("Before.");
});

test("opening one book from another never mixes their words", async () => {
  await newBook(page, "First of two");
  await page.keyboard.type("Words of the first.");
  await page.keyboard.press("Control+w");
  await newBook(page, "Second of two");
  await page.keyboard.type("Words of the second.");
  await page.getByRole("button", { name: "Main menu" }).click();
  await menu("First of two").click();
  await expect.poll(() => text(page)).toBe("Words of the first.");
  await page.locator(".ProseMirror").first().click();
  await page.keyboard.press("End");
  await page.keyboard.type(" More.");
  await saved(page);
  await page.getByRole("button", { name: "Main menu" }).click();
  await menu("Second of two").click();
  await expect.poll(() => text(page)).toBe("Words of the second.");
});

test("goals, record and session", async () => {
  await newBook(page, "Goals");
  await page.keyboard.type("Seven words are enough for a test.");
  await page.keyboard.press("Control+6");
  await page.getByRole("button", { name: /Goals and deadline/ }).click();
  await page.getByLabel("Words on a writing day").fill("5");
  await page.getByLabel("Length of the book").fill("70000");
  const d = new Date(Date.now() + 40 * 86_400_000).toISOString().slice(0, 10);
  await page.getByLabel("Finish the draft by").fill(d);
  await expect(page.getByRole("dialog")).toContainText("on each of");
  await page.getByRole("button", { name: "Save" }).click();
  await expect(page.locator("footer").last()).toContainText(/goal reached/);
  await expect(page.locator("[data-record]")).toContainText("Longest run");
});

for (const [file, chapters, words] of [
  ["Salt Road.docx", "2 chapters", "Ines walked to the sea"],
  ["Harbour.rtf", "2 chapters", "The harbour smelled of tar and oranges."],
  ["Lantern.scriv", "2 chapters", "First light on the lantern glass."],
  ["hard.md", "4 chapters", "The kettle had gone cold"],
] as const)
  test(`import ${file}`, async () => {
    await shelf(page);
    await answer(page, given(file));
    await page.getByRole("button", { name: "Import a manuscript" }).click();
    await page.getByRole("button", { name: file.endsWith("scriv") ? "Scrivener project folder" : "Choose a file" }).click();
    await expect(page.getByRole("dialog")).toContainText(chapters);
    await page.getByRole("button", { name: "Make a book of it" }).click();
    await expect.poll(() => text(page)).toContain(words);
    if (file.endsWith("docx")) {
      await expect(page.locator("[data-remark]").first()).toHaveText("The gate");
      await expect(page.locator("[data-note]")).toHaveCount(1);
      await expect(page.locator(".ProseMirror ins").first()).toHaveText("Added words.");
      await expect(page.locator(".ProseMirror em").first()).toHaveText("sea");
    }
    if (file.endsWith("rtf")) await expect.poll(() => text(page)).toContain("“Café?” she asked. Łódź.".replace("ź", "Ÿ"));
    if (file.endsWith("scriv")) await expect(page.getByRole("region", { name: "Notes" })).toContainText("Prices of oil");
  });

test("a damaged import says what is wrong and leaves a way on", async () => {
  await shelf(page);
  await answer(page, given("broken.docx"));
  await page.getByRole("button", { name: "Import a manuscript" }).click();
  await page.getByRole("button", { name: "Choose a file" }).click();
  await expect(page.locator(".border-russet")).toBeVisible();
  await expect(page.getByRole("button", { name: "Make a book of it" })).toBeDisabled();
  await page.keyboard.press("Escape");
  await expect(page.getByRole("dialog")).toHaveCount(0);
});

test("every export from the book room", async () => {
  await shelf(page);
  await page.getByRole("button", { name: "Open hard" }).click();
  await page.keyboard.press("Control+7");
  await page.locator("[data-page]").first().waitFor({ timeout: 30_000 });
  await answer(page, given("cover.jpg"));
  await page.getByRole("button", { name: "Choose a picture" }).click();
  await expect(page.getByAltText("Cover", { exact: true })).toBeVisible();
  for (const [name, file] of [
    [/E-book/, "book.epub"],
    [/Print-ready/, "book.pdf"],
    [/Markdown/, "book.md"],
    [/Plain text/, "book.txt"],
    [/Word \(DOCX\)/, "book.docx"],
    [/^PDF$/, "manuscript.pdf"],
  ] as const) {
    await answer(page, out(file));
    await page.getByRole("button", { name }).click();
    await expect(page.locator("[data-making]")).toContainText(`Made. ${file}`, { timeout: 30_000 });
    expect(statSync(out(file)).size).toBeGreaterThan(500);
  }
  expect(readFileSync(out("book.md"), "utf8")).toContain("The Long Way");
  const report = execFileSync("java", ["-jar", ".fixtures/epubcheck/epubcheck-5.4.0/epubcheck.jar", out("book.epub")], {
    encoding: "utf8",
  });
  expect(report).toContain("No errors or warnings detected");
});

test("continuity: finds slips, goes there, remembers what is meant", async () => {
  await newBook(page, "Slips");
  await page.keyboard.type("Clara Moss had blue eyes. Clara Moss laughed. Later Clara Moss sat with Clara Moss.");
  await page.keyboard.press("Control+Enter");
  await expect(page.locator(".ProseMirror")).toHaveCount(2);
  await page.keyboard.type("They met on the 31st of June. Clara Moss looked up. Her brown eyes were kind. Then Clara Moss left.");
  await saved(page);
  await page.keyboard.press("Control+5");
  // No cast yet: the names are read out of the book.
  await expect(page.getByRole("heading", { name: "Who is in this book?" })).toBeVisible();
  await page.getByRole("checkbox", { name: /Clara Moss/ }).check();
  await page.getByRole("button", { name: /Add 1 name/ }).click();
  const list = page.getByRole("navigation", { name: "Slips" });
  await expect(list).toContainText("Clara Moss’s eyes are blue, then brown");
  await expect(list).toContainText("There is no 31 June");
  // Straight to the words, with them selected.
  await page.locator("[data-strip]").nth(1).click();
  await expect(page.locator(".ProseMirror").first()).toBeVisible();
  await expect.poll(() => page.evaluate(() => getSelection()?.toString())).toBe("brown eyes");
  await page.keyboard.press("Control+5");
  await list.getByRole("button", { name: /31 June/ }).click();
  await page.getByRole("button", { name: "This is meant" }).click();
  await expect(list).not.toContainText("31 June");
  // Choosing the truth leaves only the place to change.
  await page.getByRole("button", { name: "Blue", exact: true }).click();
  await expect(list).toContainText("Clara Moss’s eyes are blue in your notes, but brown in the text");
  await page.getByRole("radio", { name: "What the book says" }).click();
  await expect(page.locator("main")).toContainText("Everything the text states outright");
  await page.reload();
  await page.getByRole("button", { name: /Slips/ }).first().click();
  await page.keyboard.press("Control+5");
  await expect(list).toContainText("in your notes");
  await expect(list).not.toContainText("31 June");
});

test("an editor's Word file comes home as revision marks", async () => {
  await newBook(page, "Round trip");
  await page.keyboard.type("She walked to the door and opened it.");
  await page.keyboard.press("Enter");
  await page.keyboard.type("Nobody had seen the boat leave.");
  await page.keyboard.press("Control+Enter");
  await expect(page.locator(".ProseMirror")).toHaveCount(2);
  await page.keyboard.type("The harbour was very quiet that night.");
  await page.keyboard.press("Enter");
  await page.keyboard.type("Then a lamp was lit.");
  await saved(page);
  await call(page, "export", { path: out("sent.docx"), job: { kind: "docx", options: { titlePage: true } }, id: 1 });
  execFileSync("python", ["-I", "tools/edit_like_an_editor.py", out("sent.docx"), out("back.docx")]);
  // Written after the file had left.
  await page.keyboard.type(" It burned until morning.");
  await saved(page);
  await page.getByRole("button", { name: "Main menu" }).click();
  await menu(/editor/).click();
  await answer(page, out("back.docx"));
  await page.getByRole("button", { name: "Choose the Word file" }).click();
  const d = page.getByRole("dialog");
  await expect(d).toContainText("1 word added, 2 struck out and 1 comment, in 2 scenes");
  await d.getByRole("button", { name: "Put the changes in" }).click();
  await expect(d).toHaveCount(0);
  const first = page.locator(".ProseMirror").first();
  await expect(first.locator("del")).toHaveText("walked");
  await expect(first.locator("ins")).toHaveText("strode");
  await expect(page.getByRole("textbox", { name: "Comment" }).first()).toHaveValue("Mara Editor: Who would have?");
  await page.getByRole("button", { name: "Accept all" }).click();
  await expect.poll(() => text(page)).toMatch(/^She strode to the door/);
  await saved(page);
  await page.getByRole("button", { name: "Next" }).click();
  await expect(page.locator(".ProseMirror").nth(1).locator("del")).toContainText("very");
  await page.getByRole("button", { name: "Decline all" }).click();
  await expect.poll(() => text(page, 1)).toContain("The harbour was very quiet that night.");
  expect(await text(page, 1)).toContain("It burned until morning.");
});

test("reading aloud follows the text", async () => {
  await newBook(page, "Voice");
  await page.keyboard.type("This sentence is read by a voice in Windows. And then another one.");
  await page.keyboard.press("Home");
  await page.keyboard.press("F8");
  await expect(page.getByLabel("Reading aloud")).toBeVisible({ timeout: 10_000 });
  await expect(page.locator(".p-spoken, .p-voice, .p-read").first()).toBeVisible({ timeout: 10_000 });
  await page.keyboard.press("F8");
  await expect(page.getByLabel("Reading aloud")).toHaveCount(0);
});

test("spelling and repeated words", async () => {
  await newBook(page, "Checks");
  await page.keyboard.type("The lantern swung. The lantern glowed glowed. A misspeled wrd. ");
  await expect(page.locator(".p-spell").first()).toBeVisible({ timeout: 8000 });
  await expect(page.locator(".p-spell")).toHaveText(["misspeled", "wrd"]);
  await page.locator(".p-spell").first().click({ button: "right" });
  await menu("misspelled").click();
  await expect.poll(() => text(page)).toContain("A misspelled");
  await page.keyboard.press("F7");
  await page.getByRole("switch", { name: /Mark repeats in this scene/ }).click();
  await expect(page.locator(".p-double").first()).toBeVisible();
  await expect(page.locator(".p-echo").first()).toBeVisible();
});

test("focus mode, typewriter, theme and shortcuts sheet", async () => {
  await sample(page);
  await page.keyboard.press("F11");
  await expect(page.getByLabel("Binder", { exact: true })).toHaveCount(0);
  await page.keyboard.press("Escape");
  await expect(page.getByLabel("Binder", { exact: true })).toBeVisible();
  await page.keyboard.press("Control+,");
  await page
    .getByRole("radio", { name: "After sunset" })
    .or(page.getByRole("button", { name: "After sunset" }))
    .first()
    .click();
  await expect(page.locator("html")).toHaveAttribute("data-theme", "dark");
  await page
    .getByRole("radio", { name: "Late afternoon" })
    .or(page.getByRole("button", { name: "Late afternoon" }))
    .first()
    .click();
  await page.keyboard.press("Escape");
  await page.keyboard.press("F1");
  await expect(page.getByRole("dialog")).toContainText("Keyboard shortcuts");
  await page.keyboard.press("Escape");
});

test("export everything", async () => {
  await shelf(page);
  const { mkdirSync } = await import("node:fs");
  mkdirSync(out("all"), { recursive: true });
  await answer(page, out("all"));
  await page.keyboard.press("Control+,");
  await page.getByRole("tab", { name: "Your data" }).click();
  await page.getByRole("button", { name: "Export everything" }).click();
  await expect(page.getByRole("dialog")).toContainText("Done:", { timeout: 30_000 });
  const top = readdirSync(out("all"));
  expect(top.length).toBe(1);
  expect(existsSync(out(`all/${top[0]}`))).toBe(true);
});

test("no script errors on the way", () => {
  expect(errors).toEqual([]);
});
