// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { expect, test } from "vitest";
import type { Kind, Node, Section } from "@/lib/ipc";
import { treeOf } from "@/lib/tree";
import { bookRows, dropAt } from "./rows";

let id = 0;
const node = (kind: Kind, parent: number | null, pos: number, words = 0, section: Section = "body"): Node => ({
  id: ++id,
  parent,
  section,
  kind,
  role: "",
  pos,
  title: `${kind} ${id}`,
  synopsis: "",
  notes: "",
  status: "",
  label: "",
  pov: null,
  storyDate: "",
  target: 0,
  include: true,
  numbered: true,
  trashed: null,
  words,
  modified: 0,
  rev: 0,
});
const c1 = node("chapter", null, 0);
const s1 = node("scene", c1.id, 0, 3000);
const s2 = node("scene", c1.id, 1, 3000);
const c2 = node("chapter", null, 1);
const s3 = node("scene", c2.id, 0, 300);
const t = treeOf(new Map([c1, s1, s2, c2, s3].map((n) => [n.id, n])));
const rows = bookRows(t, new Set(), 300);
const at = (n: Node) => rows.findIndex((r) => r.node?.id === n.id);

test("a longer chapter is a thicker gathering", () => {
  expect(rows[at(s2)]!.edge).toBeGreaterThan(rows[at(s3)]!.edge);
  expect(rows[at(s1)]!.edge).toBe(0);
});
test("scenes land beside scenes or at the head of an open chapter", () => {
  expect(dropAt(rows, at(s2), true, [s3], t)).toMatchObject({ parent: c1.id, at: 2, side: "after" });
  expect(dropAt(rows, at(c2), true, [s1], t)).toMatchObject({ parent: c2.id, at: 0 });
  expect(dropAt(rows, 0, true, [s1], t)).toBeNull();
});
test("chapters land between chapters, never inside one", () => {
  expect(dropAt(rows, at(s2), true, [c2], t)).toMatchObject({ parent: null, at: 1 });
  expect(dropAt(rows, at(s1), true, [c2], t)).toBeNull();
  expect(dropAt(rows, at(c1), false, [c2], t)).toMatchObject({ parent: null, at: 0 });
});
