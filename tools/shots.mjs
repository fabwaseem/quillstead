// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
// Pictures of every screen of the running app. node tools/shots.mjs [light|dark|both] [width] [height] [scale] [folder]
import { mkdirSync } from "node:fs";
import { resolve } from "node:path";
import { attach } from "./app.mjs";

const [which = "both", w = "1440", h = "900", scale = "1", dir = "docs/screenshots"] = process.argv.slice(2);
mkdirSync(dir, { recursive: true });
const { page, browser, cdp } = await attach(Number(w), Number(h), Number(scale));
const call = (c, a = {}) => page.evaluate(([c, a]) => window.__TAURI_INTERNALS__.invoke(c, a), [c, a]);
const wait = (ms) => page.waitForTimeout(ms);
const key = (k) => page.keyboard.press(k);
const missed = [];
const size = () =>
  cdp.send("Emulation.setDeviceMetricsOverride", { width: Number(w), height: Number(h), deviceScaleFactor: Number(scale), mobile: false });
const near = (name) => page.getByRole("button", { name }).first();
for (const theme of which === "both" ? ["light", "dark"] : [which]) {
  const shot = async (name) => {
    await wait(260);
    await page.screenshot({ path: `${dir}/${theme}-${name}.png` });
  };
  /** One broken step must not cost the other pictures. */
  const step = async (name, f) => {
    try {
      await f();
      await shot(name);
    } catch (e) {
      missed.push(`${theme}-${name}: ${String(e.message).split("\n")[0]}`);
    }
    for (let i = 0; i < 3 && (await page.getByRole("dialog").count()); i++) {
      await key("Escape");
      await wait(200);
    }
  };
  const command = async (text) => {
    await key("Control+k");
    await page.keyboard.type(text);
    await wait(200);
    await key("Enter");
    await wait(400);
  };
  await call("book_close").catch(() => {});
  await call("setting_set", { key: "pref.theme", value: JSON.stringify(theme) });
  await page.reload();
  await near("New book").waitFor();
  page.setDefaultTimeout(6000);
  await step("home", () => wait(200));
  await step("new-book", () => near("New book").click());
  await step("import-empty", () => key("Control+Shift+o"));
  const given = (n) =>
    page.evaluate(
      (p) => {
        window.__answers = [p];
      },
      resolve(".fixtures/import", n),
    );
  await step("import-preview", async () => {
    await key("Control+Shift+o");
    await given("Two Cases.md");
    await near("Choose a file").click();
    await page.getByText(/^Found/).waitFor();
  });
  await step("import-error", async () => {
    await key("Control+Shift+o");
    await given("broken.docx");
    await near("Choose a file").click();
    await wait(600);
  });
  await page
    .getByRole("button", { name: /Look around in a sample|Open The Secret Garden/ })
    .first()
    .click();
  await near("Write").waitFor();
  await key("Control+1");
  await page.locator(".ProseMirror").first().waitFor();
  await step("write", () => page.locator(".ProseMirror p").nth(2).click());
  for (const t of ["Comments", "Snapshots", "Checks", "Notes"])
    await step(`panel-${t.toLowerCase()}`, () => page.getByRole("tab", { name: t }).click());
  await step("find", async () => {
    await key("Control+f");
    await page.keyboard.type("garden");
    await wait(500);
  });
  await key("Escape");
  await step("focus", async () => {
    await page.locator(".ProseMirror p").nth(2).click();
    await key("F11");
  });
  await key("Escape");
  // Leaving the full screen drops the emulated size.
  await size();
  await step("corkboard", () => key("Control+2"));
  await step("outline", () => key("Control+3"));
  await step("cast", () => key("Control+4"));
  await step("continuity", async () => {
    await key("Control+5");
    await page.getByText(/words read on this computer/).waitFor();
  });
  await step("continuity-known", () => page.getByRole("radio", { name: "What the book says" }).click());
  await step("names", async () => {
    await page.getByRole("button", { name: "More" }).click();
    await page.getByRole("menuitem", { name: /Find names/ }).click();
    await wait(900);
  });
  await key("Control+1");
  await step("record", () => key("Control+6"));
  await step("book", async () => {
    await key("Control+7");
    await page.locator("[data-page]").first().waitFor({ timeout: 40_000 });
    await wait(700);
  });
  await key("Control+1");
  await step("editor-copy", () => command("Take in an editor"));
  await step("details", () => command("Book details"));
  await step("goals", () => command("Goals and deadline"));
  await step("backups", () => command("Backups"));
  await step("shortcuts", () => key("F1"));
  await step("settings", () => key("Control+,"));
  await step("palette", async () => {
    await key("Control+k");
    await page.keyboard.type("ch");
  });
  await key("Escape");
  await step("menu", () => page.getByRole("button", { name: "Main menu" }).click());
  await key("Escape");
}
await call("setting_set", { key: "pref.theme", value: '"system"' });
console.log(missed.length ? missed.join("\n") : "all taken");
await browser.close();
