// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import type { Kind, Node, Section } from "./ipc";

/** The book as a tree, rebuilt only when a node changes. */
export interface Tree {
  kids(parent: number | null, section?: Section): Node[];
  /** Scenes of the story in reading order. */
  scenes: Node[];
  /** Everything that holds text, front to back. */
  leaves: Node[];
  words(id: number): number;
  total: number;
  trash: Node[];
  chapterOf(id: number): Node | undefined;
  /** Chapter number in the book, if it has one. */
  number(id: number): number | undefined;
  under(id: number): Node[];
}

const LEAF: Kind[] = ["scene", "page", "note"];
export const holdsText = (n: Node) => LEAF.includes(n.kind);

let last: { nodes: Map<number, Node>; tree: Tree } | null = null;

export function treeOf(nodes: Map<number, Node>): Tree {
  if (last?.nodes === nodes) return last.tree;
  const by = new Map<string, Node[]>();
  const trash: Node[] = [];
  for (const n of nodes.values()) {
    if (n.trashed !== null) {
      trash.push(n);
      continue;
    }
    const k = `${n.section}:${n.parent ?? ""}`;
    const l = by.get(k);
    if (l) l.push(n);
    else by.set(k, [n]);
  }
  for (const l of by.values()) l.sort((a, b) => a.pos - b.pos || a.id - b.id);
  trash.sort((a, b) => (b.trashed ?? 0) - (a.trashed ?? 0));
  const kids = (parent: number | null, section: Section = "body") => by.get(`${section}:${parent ?? ""}`) ?? [];
  const sums = new Map<number, number>();
  const numbers = new Map<number, number>();
  const leaves: Node[] = [];
  const scenes: Node[] = [];
  let count = 0;
  const walk = (n: Node, depth: number): number => {
    let w = n.words;
    if (holdsText(n)) {
      leaves.push(n);
      if (n.kind === "scene") scenes.push(n);
    }
    if (n.kind === "chapter" && n.numbered && n.include) numbers.set(n.id, ++count);
    if (depth < 20) for (const k of kids(n.id, n.section)) w += walk(k, depth + 1);
    sums.set(n.id, w);
    return w;
  };
  let total = 0;
  for (const s of ["front", "body", "back", "notes"] as Section[])
    for (const n of kids(null, s)) {
      const w = walk(n, 0);
      if (s === "body") total += w;
    }
  const under = (id: number): Node[] => {
    const n = nodes.get(id);
    if (!n) return [];
    return [n, ...kids(id, n.section).flatMap((k) => under(k.id))];
  };
  const tree: Tree = {
    kids,
    scenes,
    leaves,
    trash,
    total,
    under,
    words: (id) => sums.get(id) ?? 0,
    number: (id) => numbers.get(id),
    chapterOf: (id) => {
      let n = nodes.get(id);
      while (n && n.kind !== "chapter") n = n.parent === null ? undefined : nodes.get(n.parent);
      return n;
    },
  };
  last = { nodes, tree };
  return tree;
}

export function nameOf(n: Node, tree?: Tree): string {
  if (n.title.trim()) return n.title;
  if (n.kind === "chapter") {
    const k = tree?.number(n.id);
    return k ? `Chapter ${k}` : "Untitled chapter";
  }
  if (n.kind === "scene") return n.synopsis ? n.synopsis.slice(0, 60) : "Untitled scene";
  return `Untitled ${n.kind}`;
}
