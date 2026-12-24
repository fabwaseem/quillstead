// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
/** Must match `count_words` in `src-tauri/src/core/doc.rs`. */
export function countWords(s: string): number {
  let n = 0;
  for (const w of s.split(/[\s—–]+/)) if (/[\p{L}\p{N}]/u.test(w)) n++;
  return n;
}

export const num = (n: number) => n.toLocaleString("en-GB");
export const plural = (n: number, one: string, many = `${one}s`) => `${num(n)} ${n === 1 ? one : many}`;

/** Reading aloud speed of a silent reader: about 250 words a minute. */
export function readingTime(words: number): string {
  const m = Math.max(1, Math.round(words / 250));
  return m < 60 ? `${m} min` : `${Math.floor(m / 60)} h ${m % 60} min`;
}

export function when(ms: number, now = Date.now()): string {
  const d = new Date(ms);
  const time = d.toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" });
  const day = (t: number) => new Date(t).toDateString();
  if (day(ms) === day(now)) return `Today, ${time}`;
  if (day(ms) === day(now - 86_400_000)) return `Yesterday, ${time}`;
  return `${d.toLocaleDateString("en-GB", { day: "numeric", month: "short", year: "numeric" })}, ${time}`;
}
