// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { expect, test } from "vitest";
import { schema } from "@/features/editor/schema";
import { placesIn } from "./hits";

const doc = schema.nodeFromJSON({
  type: "doc",
  content: [
    {
      type: "paragraph",
      content: [
        { type: "text", text: "Don’t. " },
        { type: "text", text: "don", marks: [{ type: "em" }] },
        { type: "footnote" },
        { type: "text", text: "'t stop" },
      ],
    },
    { type: "scene_break" },
    {
      type: "paragraph",
      content: [
        { type: "text", text: "don't", marks: [{ type: "del" }] },
        { type: "text", text: "Undon't don't" },
      ],
    },
  ],
});
test("finds matches across formatting, quotes and notes, but not in struck text", () => {
  const p = placesIn(doc, { text: "don't", matchCase: false, wholeWord: false });
  expect(p.map(([a, b]) => doc.textBetween(a, b))).toEqual(["Don’t", "don't", "don't", "don't"]);
  expect(placesIn(doc, { text: "don't", matchCase: true, wholeWord: true })).toHaveLength(2);
});
