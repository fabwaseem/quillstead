// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
// Attaches to the running app over its test port. Used by the screenshot and measuring scripts.
import { chromium } from "@playwright/test";

export async function attach(width = 1440, height = 900, scale = 1) {
  const browser = await chromium.connectOverCDP("http://127.0.0.1:9344");
  // Right after a start the window is still blank.
  let page;
  for (let i = 0; i < 60 && !page; i++) {
    page = browser
      .contexts()[0]
      .pages()
      .find((p) => /localhost/.test(p.url()));
    if (!page) await new Promise((r) => setTimeout(r, 250));
  }
  if (!page) throw new Error("Quillstead is not running with its test port open.");
  page.on("pageerror", (e) => console.log("PAGE ERROR", e.message));
  page.on("console", (m) => /error|warning/.test(m.type()) && console.log("CONSOLE", m.text().slice(0, 300)));
  const cdp = await page.context().newCDPSession(page);
  await cdp.send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: scale, mobile: false });
  return { browser, page, cdp };
}
