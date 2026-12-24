// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
// One real job in the release program, timed. Needs `A Study in Scarlet` and `The Sign of the Four` as `.fixtures/import/Two Cases.md`: a messy manuscript in, slips found, a Word round trip, a finished e-book and print PDF out.
import { execFileSync } from "node:child_process";
import { mkdirSync, statSync } from "node:fs";
import { resolve } from "node:path";
import { attach } from "./app.mjs";

const dir = resolve(".fixtures/job");
mkdirSync(dir, { recursive: true });
const { page, browser } = await attach();
const call = (c, a = {}) => page.evaluate(([c, a]) => window.__TAURI_INTERNALS__.invoke(c, a), [c, a]);
const answer = (p) =>
  page.evaluate((p) => {
    window.__answers = [p];
  }, p);
const timed = async (what, f) => {
  const t = performance.now();
  const r = await f();
  console.log(`${what}: ${Math.round(performance.now() - t)} ms`);
  return r;
};
page.setDefaultTimeout(60_000);
const broken = [];
await page.exposeFunction("__csp", (s) => broken.push(s)).catch(() => {});
await call("book_close").catch(() => {});
await page.reload();
await page.evaluate(() =>
  document.addEventListener("securitypolicyviolation", (e) => window.__csp(`${e.violatedDirective} ${e.blockedURI}`)),
);
await page.getByRole("button", { name: "New book" }).first().waitFor();
await page.keyboard.press("Control+Shift+o");
await answer(resolve(".fixtures/import/Two Cases.md"));
await timed("read the 86,000 word manuscript", async () => {
  await page.getByRole("button", { name: "Choose a file" }).click();
  await page.getByText(/^Found/).waitFor();
});
await timed("make a book of it and show the text", async () => {
  await page.getByRole("button", { name: "Make a book of it" }).click();
  await page.locator(".ProseMirror p").first().waitFor();
});
await page.keyboard.press("Control+5");
await timed("find the names", () => page.getByRole("heading", { name: "Who is in this book?" }).waitFor());
await page.waitForTimeout(500);
const list = page.getByRole("navigation", { name: "Slips" });
await timed("add the cast and check the whole book", async () => {
  await page.getByRole("button", { name: /^Add \d+ names/ }).click();
  await page.getByText(/names added to the cast/).waitFor();
  // The names turn up in the slips once the second reading is done.
  await list.locator("button").first().waitFor();
});
console.log((await list.innerText()).replace(/\n+/g, " | ").slice(0, 700));
const out = (n) => `${dir}\\${n}`.replaceAll("/", "\\");
const word = out("to-editor.docx");
await timed("write the manuscript for an editor (DOCX)", () =>
  call("export", { path: word, job: { kind: "docx", options: { titlePage: true } }, id: 71 }),
);
// Four plain edits, made without tracking.
execFileSync("python", [
  "-I",
  "-c",
  `import sys, zipfile
a, b = sys.argv[1:]
z = zipfile.ZipFile(a); o = zipfile.ZipFile(b, "w", zipfile.ZIP_DEFLATED)
for n in z.namelist():
    d = z.read(n)
    if n == "word/document.xml":
        t = d.decode("utf8")
        for x, y in [("made no remark", "said nothing"), ("wounded leg", "wounded shoulder"), ("took my degree", "received my degree"), ("bull pup", "bull terrier")]:
            assert x in t, x
            t = t.replace(x, y, 1)
        d = t.encode("utf8")
    o.writestr(n, d)
o.close()`,
  word,
  out("back.docx"),
]);
const back = await timed("read the editor's copy against the book", () => call("returned_read", { path: out("back.docx") }));
console.log("  ", JSON.stringify(back).slice(0, 260));
await timed("first set of the print pages", async () => {
  await page.keyboard.press("Control+7");
  await page.locator("[data-page]").first().waitFor();
});
await timed("write the e-book (EPUB)", () => call("export", { path: out("book.epub"), job: { kind: "epub", design: {} }, id: 72 }));
await timed("write the print PDF", () => call("export", { path: out("book.pdf"), job: { kind: "pdf", design: {} }, id: 73 }));
for (const f of ["to-editor.docx", "book.epub", "book.pdf"]) console.log(f, Math.round(statSync(`${dir}/${f}`).size / 1024), "KB");
console.log(broken.length ? `CONTENT POLICY: ${[...new Set(broken)].join("; ")}` : "no content policy violations");
await browser.close();
