// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import type { Goals, Sitting } from "@/lib/ipc";

export interface DaySum {
  day: string;
  added: number;
  net: number;
  ms: number;
}
const iso = (d: Date) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
export const shift = (day: string, n: number) => {
  const d = new Date(`${day}T12:00:00`);
  d.setDate(d.getDate() + n);
  return iso(d);
};
export const weekday = (day: string) => new Date(`${day}T12:00:00`).getDay();
export const between = (a: string, b: string) => Math.round((Date.parse(`${b}T12:00:00`) - Date.parse(`${a}T12:00:00`)) / 86_400_000);

export function byDay(s: Sitting[]): Map<string, DaySum> {
  const m = new Map<string, DaySum>();
  for (const x of s) {
    const d = m.get(x.day) ?? { day: x.day, added: 0, net: 0, ms: 0 };
    d.added += x.added;
    d.net += x.added - x.removed;
    d.ms += x.ended - x.started;
    m.set(x.day, d);
  }
  return m;
}

/**
 * Days in a row with words. Rest days neither break nor lengthen it, and today only counts
 * once something was written, so a morning never opens with a broken streak.
 */
export function streak(days: Map<string, DaySum>, today: string, rest: number[]): { now: number; best: number } {
  const wrote = (d: string) => (days.get(d)?.added ?? 0) > 0;
  let now = 0;
  let d = wrote(today) ? today : shift(today, -1);
  while (wrote(d) || (rest.includes(weekday(d)) && rest.length < 7 && between(d, today) < 4000)) {
    if (wrote(d)) now++;
    d = shift(d, -1);
  }
  let best = now;
  let run = 0;
  const first = [...days.keys()].sort()[0];
  if (first)
    for (let x = first; x <= today; x = shift(x, 1)) {
      if (wrote(x)) best = Math.max(best, ++run);
      else if (!rest.includes(weekday(x)) && x !== today) run = 0;
    }
  return { now, best };
}

/** What each writing day until the deadline asks for. */
export function pace(goals: Goals, total: number, today: string): { days: number; each: number } | null {
  if (!goals.total || !goals.deadline || goals.deadline < today) return null;
  let days = 0;
  for (let d = today; d <= goals.deadline && days < 5000; d = shift(d, 1)) if (!goals.rest.includes(weekday(d))) days++;
  return { days, each: Math.ceil(Math.max(0, goals.total - total) / Math.max(1, days)) };
}
