// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { expect, test } from "vitest";
import { quoteFor } from "./keys";

test("quotes open and close where they should", () => {
  const type = (s: string, style: "english" | "french" | "german" = "english") =>
    [...s].reduce((o, c) => o + (c === '"' || c === "'" ? quoteFor(c, o.slice(-1), style) : c), "");
  expect(type(`"It's 'odd'," she said—"now."`)).toBe("“It’s ‘odd’,” she said—“now.”");
  expect(type(`"Ja"`, "german")).toBe("„Ja“");
  expect(type(`("a")`)).toBe("(“a”)");
  expect(type(`"Oui"`, "french")).toBe("«\u00a0Oui\u00a0»");
});
