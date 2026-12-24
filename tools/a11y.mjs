// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
// axe-core over every main screen and dialog of the running app, light and dark, then a walk with the Tab key.
import { readFileSync } from "node:fs";
import { attach } from "./app.mjs";

const { page, browser } = await attach(Number(process.argv[2] ?? 1440), Number(process.argv[3] ?? 900));
const source = readFileSync("node_modules/axe-core/axe.min.js", "utf8");
const call = (c, a = {}) => page.evaluate(([c, a]) => window.__TAURI_INTERNALS__.invoke(c, a), [c, a]);
const near = (name) => page.getByRole("button", { name }).first();
const key = (k) => page.keyboard.press(k);
let faults = 0;
let screens = 0;
const check = async (name) => {
  await page.waitForTimeout(450);
  const found = await page.evaluate(async () => {
    const r = await window.axe.run(document, {
      runOnly: ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa", "best-practice"],
      rules: { region: { enabled: false }, "page-has-heading-one": { enabled: false } },
    });
    return r.violations.map(
      (v) =>
        `${v.id} (${v.impact}) x${v.nodes.length}: ${v.nodes
          .slice(0, 3)
          .map((n) => `${n.html.slice(0, 130)} — ${(n.any[0] ?? n.all[0] ?? n.none[0])?.message ?? ""}`)
          .join("\n      ")}`,
    );
  });
  screens++;
  faults += found.length;
  if (found.length) console.log(`${name}\n    ${found.join("\n    ")}`);
};
const dialog = async (name, open) => {
  await open();
  await check(name);
  for (let i = 0; i < 3 && (await page.getByRole("dialog").count()); i++) {
    await key("Escape");
    await page.waitForTimeout(220);
  }
};
const command = async (t) => {
  await key("Control+k");
  await page.keyboard.type(t);
  await page.waitForTimeout(200);
  await key("Enter");
};
for (const theme of process.argv[4] === "keys"
  ? []
  : [process.argv[4] === "both" ? ["light", "dark"] : (process.argv[4] ?? ["light", "dark"])].flat()) {
  await call("book_close").catch(() => {});
  await call("setting_set", { key: "pref.theme", value: JSON.stringify(theme) });
  await page.reload();
  await near("New book").waitFor();
  await page.evaluate(source);
  await check(`${theme} home`);
  await dialog(`${theme} new book`, () => near("New book").click());
  await dialog(`${theme} import`, () => key("Control+Shift+o"));
  await page
    .getByRole("button", { name: /Look around in a sample|Open The Secret Garden/ })
    .first()
    .click();
  await near("Write").waitFor();
  const views = ["write", "corkboard", "outline", "cast", "continuity", "record", "make the book"];
  for (const [i, v] of views.entries()) {
    await key(`Control+${i + 1}`);
    await page.waitForTimeout(v === "make the book" ? 6000 : 700);
    await check(`${theme} ${v}`);
  }
  await key("Control+1");
  for (const t of ["Comments", "Snapshots", "Checks", "Notes"]) {
    await page.getByRole("tab", { name: t }).click();
    await check(`${theme} panel ${t}`);
  }
  await key("Control+f");
  await page.keyboard.type("garden");
  await check(`${theme} find`);
  await key("Escape");
  await dialog(`${theme} settings`, () => key("Control+,"));
  await dialog(`${theme} shortcuts`, () => key("F1"));
  await dialog(`${theme} palette`, () => key("Control+k"));
  for (const c of ["Backups", "Goals and deadline", "Book details", "Take in an editor"]) await dialog(`${theme} ${c}`, () => command(c));
}
console.log(`${screens} screens checked, ${faults} kinds of fault`);

// Tab from the start of the window: every stop must be seen, named and marked.
const bad = [];
for (const [i, v] of ["write", "corkboard", "outline", "cast", "continuity", "record", "make the book"].entries()) {
  await key(`Control+${i + 1}`);
  await page.waitForTimeout(900);
  await page.evaluate(() => document.activeElement?.blur());
  const seen = new Set();
  for (let n = 0; n < 60; n++) {
    await key("Tab");
    await page.waitForTimeout(40);
    const s = await page.evaluate(() => {
      const e = document.activeElement;
      if (!e || e === document.body) return null;
      const r = e.getBoundingClientRect();
      const c = getComputedStyle(e);
      const name =
        e.getAttribute("aria-label") ||
        document.getElementById(e.getAttribute("aria-labelledby"))?.textContent ||
        e.labels?.[0]?.textContent ||
        e.getAttribute("title") ||
        e.textContent?.trim() ||
        e.getAttribute("placeholder") ||
        "";
      const marked = c.outlineStyle !== "none" && Number.parseFloat(c.outlineWidth) > 0;
      const ring = marked || c.boxShadow !== "none" || e.classList.contains("ProseMirror") || !!e.closest(".field:focus-within");
      return {
        id: `${e.tagName}.${name.slice(0, 40)}`,
        name: !!name,
        seen: r.width > 0 && r.height > 0 && r.bottom > 0 && r.top < innerHeight,
        ring,
      };
    });
    if (!s) continue;
    seen.add(s.id);
    if (!s.name || !s.seen || !s.ring) bad.push(`${v}: ${JSON.stringify(s)}`);
    if (s.id.startsWith("DIV.") && /manuscript/i.test(s.id)) break;
  }
  console.log(`${v}: ${seen.size} stops`);
}
console.log([...new Set(bad)].join("\n") || "every stop is named, on screen and marked");
await call("setting_set", { key: "pref.theme", value: '"system"' });
await browser.close();
process.exit(faults || bad.length ? 1 : 0);
