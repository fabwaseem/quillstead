// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { expect, test } from "vitest";
import { countWords, readingTime, when } from "./words";

test("counts like the Rust side", () => {
  expect(countWords("Well—she said, “don’t” … 42 half-asleep")).toBe(6);
  expect(countWords(" \n — * ")).toBe(0);
});
test("times read naturally", () => {
  expect(readingTime(100)).toBe("1 min");
  expect(readingTime(90_000)).toBe("6 h 0 min");
  const now = new Date(2026, 5, 10, 12).getTime();
  expect(when(now - 3_600_000, now)).toBe("Today, 11:00");
  expect(when(now - 86_400_000, now)).toBe("Yesterday, 12:00");
});
