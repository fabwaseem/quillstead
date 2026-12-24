// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { EditorState, TextSelection } from "prosemirror-state";
import { expect, test } from "vitest";
import { N, schema } from "./schema";
import { asSuggestion, changesIn, settle } from "./suggest";

const start = (t: string) => EditorState.create({ schema, doc: N.doc!.create(null, N.paragraph!.create(null, t ? schema.text(t) : null)) });
const go = (s: EditorState, f: (s: EditorState) => EditorState["tr"]) => s.apply(asSuggestion(f(s), s));
const seen = (s: EditorState) => changesIn(s.doc).map((c) => `${c.kind}:${c.text}`);
const accept = (s: EditorState, yes: boolean) => s.apply(settle(s.tr, changesIn(s.doc), yes)).doc.textContent;

test("removing keeps the words, struck out", () => {
  const s = go(start("one two three"), (s) => s.tr.delete(5, 9));
  expect(s.doc.textContent).toBe("one two three");
  expect(seen(s)).toEqual(["del:two "]);
  expect(accept(s, true)).toBe("one three");
  expect(accept(s, false)).toBe("one two three");
});
test("replacing shows both", () => {
  const s = go(start("one two three"), (s) => s.tr.insertText("2", 5, 8));
  expect(seen(s)).toEqual(["del:two", "ins:2"]);
  expect(accept(s, true)).toBe("one 2 three");
  expect(accept(s, false)).toBe("one two three");
});
test("typing on, then deleting one's own suggestion", () => {
  let s = start("ab");
  s = s.apply(s.tr.setSelection(TextSelection.create(s.doc, 3)));
  for (const c of "xyz") s = go(s, (s) => s.tr.insertText(c));
  expect(seen(s)).toEqual(["ins:xyz"]);
  expect(s.selection.from).toBe(6);
  s = go(s, (s) => s.tr.delete(5, 6));
  expect(seen(s)).toEqual(["ins:xy"]);
});
test("backspace walks back over struck text", () => {
  let s = start("abc");
  s = s.apply(s.tr.setSelection(TextSelection.create(s.doc, 4)));
  s = go(s, (s) => s.tr.delete(3, 4));
  expect(s.selection.from).toBe(3);
  s = go(s, (s) => s.tr.delete(2, 3));
  expect([s.selection.from, seen(s)]).toEqual([2, ["del:bc"]]);
});
test("a new paragraph is made directly", () => {
  let s = start("abcd");
  s = s.apply(s.tr.setSelection(TextSelection.create(s.doc, 3)));
  s = go(s, (s) => s.tr.split(3));
  expect(s.doc.childCount).toBe(2);
  expect(s.doc.textContent).toBe("abcd");
});
test("across paragraphs nothing is joined", () => {
  let s = start("abcd");
  s = s.apply(s.tr.split(3));
  s = go(s, (s) => s.tr.delete(2, 6));
  expect(s.doc.childCount).toBe(2);
  expect(accept(s, true)).toBe("ad");
});
