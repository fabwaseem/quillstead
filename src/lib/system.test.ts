// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { expect, test } from "vitest";
import { keyText } from "./system";

test("shortcuts are written the way each system writes them", () => {
  expect(keyText("Ctrl+Shift+K", false)).toBe("Ctrl+Shift+K");
  expect(keyText("Ctrl+Shift+K", true)).toBe("⇧⌘K");
  expect(keyText("Ctrl+Alt+Enter", true)).toBe("⌥⌘↩");
  expect(keyText("F7", true)).toBe("F7");
});
