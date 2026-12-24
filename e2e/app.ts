// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { resolve } from "node:path";
import { type Browser, chromium, type Page } from "@playwright/test";

export const OUT = resolve(".fixtures/e2e");
export const out = (name: string) => resolve(OUT, name);
export const given = (name: string) => resolve(".fixtures/import", name);

/** Attach to the running app through WebView2's debugging port. */
export async function attach(): Promise<{ browser: Browser; page: Page }> {
  const browser = await chromium.connectOverCDP("http://127.0.0.1:9344");
  const page = browser
    .contexts()[0]
    ?.pages()
    .find((p) => /localhost:1444|tauri/.test(p.url()));
  if (!page) throw new Error("Quillstead is not running with its test port open.");
  const cdp = await page.context().newCDPSession(page);
  await cdp.send("Emulation.setDeviceMetricsOverride", { width: 1440, height: 900, deviceScaleFactor: 1, mobile: false });
  return { browser, page };
}

/** Windows file pickers cannot be driven from a page, so the next ones answer with these paths. Every other call reaches the real program. */
export const answer = (page: Page, ...v: (string | null)[]) =>
  page.evaluate((v) => {
    const w = window as unknown as { __answers?: unknown[] };
    w.__answers = [...(w.__answers ?? []), ...v];
  }, v);

/** Call the program directly, for checks the screen cannot show. */
export const call = <T>(page: Page, cmd: string, args: object = {}) =>
  page.evaluate(
    ([c, a]) =>
      (window as unknown as { __TAURI_INTERNALS__: { invoke(c: string, a: object): Promise<unknown> } }).__TAURI_INTERNALS__.invoke(
        c as string,
        a as object,
      ),
    [cmd, args] as const,
  ) as Promise<T>;

/** Back to the shelf with no book open. */
export async function shelf(page: Page) {
  await call(page, "book_close").catch(() => {});
  await page.reload();
  await page.getByRole("button", { name: "New book" }).first().waitFor();
}
export async function newBook(page: Page, title: string) {
  await shelf(page);
  await page.getByRole("button", { name: "New book" }).first().click();
  await page.getByLabel("Working title").fill(title);
  await page.getByLabel("Author").fill("Ada Quill");
  await page.getByRole("button", { name: "Start writing" }).click();
  await page.locator(".ProseMirror").first().click();
}
export async function sample(page: Page) {
  await shelf(page);
  await page
    .getByRole("button", { name: /Look around in a sample|Open The Secret Garden/ })
    .first()
    .click();
  // The book remembers the view it was left in.
  await page
    .getByRole("tab", { name: "Write" })
    .or(page.getByRole("button", { name: "Write", exact: true }))
    .first()
    .waitFor();
  await page.keyboard.press("Control+1");
  await page.locator(".ProseMirror").first().waitFor();
}
export const text = (page: Page, n = 0) => page.locator(".ProseMirror").nth(n).innerText();
export const saved = (page: Page) => page.locator('[data-save="saved"]').waitFor({ timeout: 5000 });
