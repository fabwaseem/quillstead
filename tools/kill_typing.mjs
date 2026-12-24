// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
// Types in the real app, ends its process in the middle of a word, starts it again and counts what is missing.
// Every word carries its number, so a gap or a word out of place shows as well as a missing end.
import { spawn } from "node:child_process";
import { resolve } from "node:path";
import { attach } from "./app.mjs";

const rounds = Number(process.argv[2] ?? 6);
let app;
const start = async () => {
  app = spawn(resolve("src-tauri/target/debug/quillstead.exe"), {
    stdio: "ignore",
    env: {
      ...process.env,
      QUILLSTEAD_DATA_DIR: resolve(".fixtures/kill-data"),
      WEBVIEW2_USER_DATA_FOLDER: resolve(".fixtures/webview"),
      WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: "--remote-debugging-port=9344",
    },
  });
  for (let i = 0; i < 80; i++) {
    try {
      const a = await attach();
      await a.page.getByRole("button", { name: "New book" }).first().waitFor({ timeout: 8000 });
      return a;
    } catch {
      await new Promise((r) => setTimeout(r, 250));
    }
  }
  throw new Error("did not start");
};
const gone = () => new Promise((r) => (app.exitCode !== null || app.signalCode ? r() : app.once("exit", r)));

const title = `Kill ${Date.now()}`;
const kept = [];
let worst = 0;
let broken = 0;
for (let i = 0; i < rounds; i++) {
  const { page } = await start();
  if (i) await page.getByRole("button", { name: `Open ${title}` }).click();
  else {
    await page.getByRole("button", { name: "New book" }).first().click();
    await page.getByLabel("Working title").fill(title);
    await page.getByRole("button", { name: "Start writing" }).click();
  }
  await page.locator(".ProseMirror").first().click();
  await page.keyboard.press("Control+End");
  // The last round may have ended inside a word.
  await page.keyboard.type(" ");
  // When each word had reached the page.
  const words = [];
  let killed = 0;
  setTimeout(
    () => {
      killed = performance.now();
      // TerminateProcess: no goodbye, no closing of files.
      app.kill("SIGKILL");
    },
    1500 + Math.random() * 2500,
  );
  try {
    while (!killed) {
      const w = `${i}x${words.length}`;
      await page.keyboard.type(`${w} `, { delay: 12 });
      if (!killed) words.push([w, performance.now()]);
    }
  } catch {
    // The page went with the program.
  }
  await gone();
  await new Promise((r) => setTimeout(r, 500));
  const back = await start();
  await back.page.getByRole("button", { name: `Open ${title}` }).click();
  await back.page.locator(".ProseMirror").first().waitFor();
  await back.page.waitForTimeout(500);
  const now = (await back.page.locator(".ProseMirror").first().textContent()).trim().split(/\s+/);
  const mine = now.slice(kept.length);
  const n = mine.filter((w, k) => w === words[k]?.[0]).length;
  // Every earlier round is still there, and this one has no holes. The last word may be cut short.
  const whole = kept.every((w, k) => now[k] === w) && n >= mine.length - 1;
  if (!whole) {
    broken++;
    console.log(`  before: ${kept.slice(-4)}  now: ${now.slice(Math.max(0, kept.length - 4))}`);
  }
  const age = n < words.length ? Math.round(killed - words[n][1]) : 0;
  worst = Math.max(worst, age);
  console.log(
    `round ${i + 1}: ${words.length} words typed, ${n} on the drive, oldest missing word ${age} ms old, in order and without gaps: ${whole}`,
  );
  kept.splice(0, kept.length, ...now);
  app.kill("SIGKILL");
  await gone();
  await new Promise((r) => setTimeout(r, 400));
}
console.log(`${rounds} kills, ${broken} with damage, at most ${worst} ms of typing lost`);
process.exit(broken ? 1 : 0);
