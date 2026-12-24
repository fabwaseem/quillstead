// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
// Key-to-paint time while typing into a big book. node tools/typing.mjs <file> "<title>" [middle|start]
import { attach } from "./app.mjs";

const { page, browser } = await attach();
const file = process.argv[2],
  title = process.argv[3],
  where = process.argv[4] ?? "middle";
await page.reload();
await page.waitForTimeout(1200);
const say = (...a) => console.log(...a);
const known = page.getByRole("button", { name: `Open ${title}` });
let t0 = Date.now();
if (await known.count()) {
  await known.first().click();
} else {
  await page.evaluate((f) => {
    window.__answers = [f];
  }, file);
  await page.keyboard.press("Control+Shift+O");
  await page.getByRole("button", { name: "Choose a file" }).click();
  await page.getByText(/^Found/).waitFor({ timeout: 60000 });
  say("read", Date.now() - t0, "ms", await page.getByText(/^Found/).innerText());
  await page.getByLabel("Title", { exact: true }).last().fill(title);
  t0 = Date.now();
  await page.getByRole("button", { name: "Make a book of it" }).click();
}
await page.locator(".ProseMirror").first().waitFor({ timeout: 60000 });
say("open to text", Date.now() - t0, "ms");
await page.waitForTimeout(1500);
const spot = await page.evaluate(async (where) => {
  const sc = document.querySelector("[data-manuscript]");
  sc.scrollTop = where === "middle" ? sc.scrollHeight / 2 : 0;
  await new Promise((r) => setTimeout(r, 2500));
  const b = sc.getBoundingClientRect();
  const p = [...document.querySelectorAll(".ProseMirror > p")].find((p) => {
    const r = p.getBoundingClientRect();
    return r.top > b.top + 200 && r.top < b.bottom - 100;
  });
  const r = p.getBoundingClientRect();
  return {
    x: r.left + 200,
    y: r.top + 12,
    scroll: sc.scrollTop,
    height: sc.scrollHeight,
    editors: document.querySelectorAll(".ProseMirror").length,
    nodes: document.querySelectorAll("*").length,
  };
}, where);
say(JSON.stringify(spot));
await page.mouse.click(spot.x, spot.y);
await page.waitForTimeout(400);
await page.evaluate(() => {
  window.__t = [];
  window.__f = [];
  let last = performance.now();
  addEventListener(
    "keydown",
    () => {
      const a = performance.now();
      requestAnimationFrame(() => {
        const c = new MessageChannel();
        c.port1.onmessage = () => window.__t.push(performance.now() - a);
        c.port2.postMessage(0);
      });
    },
    true,
  );
  const tick = (n) => {
    window.__f.push(n - last);
    last = n;
    requestAnimationFrame(tick);
  };
  requestAnimationFrame(tick);
});
const text = "The candle burned lower while she wrote, and the wind went round the house looking for a way in. ".repeat(4);
for (const c of text) {
  await page.keyboard.type(c);
  await page.waitForTimeout(22);
}
await page.waitForTimeout(1500);
const st = (a) => {
  a.sort((x, y) => x - y);
  const q = (p) => a[Math.floor((a.length - 1) * p)].toFixed(1);
  return `median ${q(0.5)}  p95 ${q(0.95)}  p99 ${q(0.99)}  max ${q(1)} ms (n=${a.length})`;
};
const r = await page.evaluate(() => ({ t: window.__t, f: window.__f }));
say("key to painted:", st(r.t));
say("frames while typing:", st(r.f));
await page.evaluate(() => {
  window.__f.length = 0;
});
for (let i = 0; i < 60; i++) {
  await page.mouse.wheel(0, 400);
  await page.waitForTimeout(16);
}
await page.waitForTimeout(500);
say("frames while scrolling:", st(await page.evaluate(() => window.__f)));
say("status", (await page.locator("footer").innerText()).replace(/\n/g, " | "));

await browser.close();
