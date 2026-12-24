// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { expect, test } from "vitest";
import { byDay, pace, streak } from "./days";

const sit = (day: string, added = 100) => ({ day, started: 0, ended: 60_000, added, removed: 20 });
test("a streak survives rest days and an unwritten today", () => {
  // 2026-12-20 is a Sunday.
  const d = byDay([sit("2026-12-18"), sit("2026-12-19"), sit("2026-12-21"), sit("2026-12-22")]);
  expect(streak(d, "2026-12-23", [0])).toEqual({ now: 4, best: 4 });
  expect(streak(d, "2026-12-23", [])).toEqual({ now: 2, best: 2 });
  expect(streak(d, "2026-12-24", [])).toEqual({ now: 0, best: 2 });
});
test("the pace leaves out rest days", () => {
  const g = { daily: 0, total: 11_000, deadline: "2026-12-31", rest: [0], session: 0 };
  expect(pace(g, 1000, "2026-12-24")).toEqual({ days: 7, each: 1429 });
  expect(pace({ ...g, deadline: "2026-01-01" }, 0, "2026-12-24")).toBeNull();
});
