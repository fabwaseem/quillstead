// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
// Makes the hard book in every theme through the real program, then has other programs judge the files.
import { execFile, execFileSync } from "node:child_process";
import { mkdirSync, rmSync } from "node:fs";
import { resolve } from "node:path";
import { promisify } from "node:util";
import { attach } from "./app.mjs";

const run = promisify(execFile);
const dir = resolve(".fixtures/outputs");
rmSync(dir, { recursive: true, force: true });
mkdirSync(dir, { recursive: true });
const { page, browser } = await attach();
const call = (c, a = {}) => page.evaluate(([c, a]) => window.__TAURI_INTERNALS__.invoke(c, a), [c, a]);
await call("book_close").catch(() => {});
await page.reload();
await page.waitForTimeout(1000);
await call("import_new", {
  path: resolve(".fixtures/import/hard.md"),
  options: { keepBreaks: false, smarten: true },
  title: "Low Water & <High>",
  author: "Ada Quill",
});
await call("meta_set", {
  key: "book",
  value: {
    title: "Low Water & <High>",
    subtitle: "A “novel”",
    author: "Ada Quill",
    series: "Tides",
    seriesNumber: "2",
    publisher: "Quay & Sons",
    year: "2026",
    language: "en-GB",
    isbnPrint: "978-0-306-40615-7",
    isbnEbook: "978-1-4028-9462-6",
    description: "Salt & <light>.",
    rights: "",
    contact: "1 Quay\nada@example.com",
    legalName: "A. Quill",
    sample: false,
  },
});
await call("cover_set", { path: resolve(".fixtures/import/cover.jpg") });
const { themes, trims } = await call("themes");
let id = 900;
const files = [];
for (const [i, t] of themes.entries()) {
  const trim = trims[i % trims.length][0];
  for (const kind of ["epub", "pdf"]) {
    const path = `${dir}/${t.id}.${kind}`.replaceAll("/", "\\");
    const r = await call("export", { path, id: id++, job: { kind, design: { theme: t.id, trim, noFonts: i === 3, rightPage: i === 2 } } });
    files.push(path);
    console.log(t.id, trim, kind, r.bytes, r.pages ?? "", r.notes.join(" "));
  }
}
const opt = (o) => ({ courier: false, a4: false, single: false, markup: false, titlePage: true, ...o });
for (const [n, options] of [
  ["times", opt({})],
  ["courier-markup", opt({ courier: true, a4: true, markup: true })],
  ["single", opt({ single: true, titlePage: false })],
])
  await call("export", { path: `${dir}\\${n}.docx`.replaceAll("/", "\\"), id: id++, job: { kind: "docx", options } });
await browser.close();
const epubs = files.filter((f) => f.endsWith("epub"));
let bad = 0;
const check = async (f) => {
  const r = await run("java", ["-jar", ".fixtures/epubcheck/epubcheck-5.4.0/epubcheck.jar", f]).catch((e) => e);
  const said = `${r.stdout}${r.stderr}`;
  const ok = /No errors or warnings detected/.test(said);
  if (!ok) bad++;
  console.log(ok ? "valid  " : "INVALID", f.split("\\").at(-1), ok ? "" : said.slice(0, 1500));
};
while (epubs.length) await Promise.all(epubs.splice(0, 3).map(check));
console.log(execFileSync("python", ["-X", "utf8", "tools/check_pdf.py", dir], { encoding: "utf8" }));
process.exit(bad ? 1 : 0);
