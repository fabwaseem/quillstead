// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import type { Node, Section } from "@/lib/ipc";
import { nameOf, type Tree } from "@/lib/tree";

export interface Row {
  key: string;
  type: "part" | "chapter" | "leaf" | "matter" | "note" | "head";
  node?: Node;
  section: Section;
  depth: number;
  height: number;
  /** Pages of this gathering, drawn as paper edges under its last row. */
  edge: number;
  first: boolean;
  last: boolean;
  /** The gathering it belongs to. */
  of: number;
  shut: boolean;
  label: string;
}

const EDGE = (pages: number) => Math.round(Math.min(56, Math.max(3, pages * 0.75)));

/** The book from front board to back board, one entry per line on screen. */
export function bookRows(t: Tree, shut: Set<number>, wpp: number): Row[] {
  const out: Row[] = [];
  const matter = (section: "front" | "back") => {
    const kids = t.kids(null, section);
    const key = section === "front" ? -1 : -2;
    const closed = shut.has(key);
    out.push({
      key: section,
      type: "head",
      section,
      depth: 0,
      height: 28 + (closed || !kids.length ? 4 : 0),
      edge: closed || !kids.length ? 4 : 0,
      first: true,
      last: closed || !kids.length,
      of: key,
      shut: closed,
      label: section === "front" ? "Front matter" : "Back matter",
    });
    if (!closed)
      kids.forEach((n, i) => {
        const last = i === kids.length - 1;
        out.push({
          key: String(n.id),
          type: "matter",
          node: n,
          section,
          depth: 1,
          height: 25 + (last ? 4 : 0),
          edge: last ? 4 : 0,
          first: false,
          last,
          of: key,
          shut: false,
          label: nameOf(n, t),
        });
      });
  };
  const chapter = (n: Node, depth: number) => {
    const kids = t.kids(n.id, "body");
    const closed = shut.has(n.id);
    const e = EDGE(t.words(n.id) / wpp);
    const only = closed || !kids.length;
    out.push({
      key: String(n.id),
      type: "chapter",
      node: n,
      section: "body",
      depth,
      height: 30 + (only ? e : 0),
      edge: only ? e : 0,
      first: true,
      last: only,
      of: n.id,
      shut: closed,
      label: nameOf(n, t),
    });
    if (!closed)
      kids.forEach((k, i) => {
        const last = i === kids.length - 1;
        out.push({
          key: String(k.id),
          type: "leaf",
          node: k,
          section: "body",
          depth: depth + 1,
          height: 26 + (last ? e : 0),
          edge: last ? e : 0,
          first: false,
          last,
          of: n.id,
          shut: false,
          label: nameOf(k, t),
        });
      });
  };
  matter("front");
  for (const n of t.kids(null, "body")) {
    if (n.kind === "part") {
      const closed = shut.has(n.id);
      const e = closed ? EDGE(t.words(n.id) / wpp) : 0;
      out.push({
        key: String(n.id),
        type: "part",
        node: n,
        section: "body",
        depth: 0,
        height: 32 + e,
        edge: e,
        first: true,
        last: true,
        of: n.id,
        shut: closed,
        label: nameOf(n, t),
      });
      if (!closed) for (const c of t.kids(n.id, "body")) chapter(c, 1);
    } else chapter(n, 0);
  }
  matter("back");
  return out;
}

export function noteRows(t: Tree, shut: Set<number>): Row[] {
  const out: Row[] = [];
  const walk = (n: Node, depth: number) => {
    const closed = shut.has(n.id);
    out.push({
      key: String(n.id),
      type: "note",
      node: n,
      section: "notes",
      depth,
      height: 26,
      edge: 0,
      first: false,
      last: false,
      of: n.id,
      shut: closed,
      label: nameOf(n, t),
    });
    if (n.kind === "folder" && !closed) for (const k of t.kids(n.id, "notes")) walk(k, depth + 1);
  };
  for (const n of t.kids(null, "notes")) walk(n, 0);
  return out;
}

export interface Drop {
  parent: number | null;
  at: number;
  /** Row and side for the line on screen; `into` lights the whole row. */
  row: number;
  side: "before" | "after" | "into";
}

/** Where things of one kind would land when let go over a row, or null where they cannot. */
export function dropAt(rows: Row[], i: number, lower: boolean, moving: Node[], t: Tree): Drop | null {
  const r = rows[i];
  const kind = moving[0]?.kind;
  if (!r || !kind || moving.some((m) => m.kind !== kind && !(["note", "folder"].includes(kind) && ["note", "folder"].includes(m.kind))))
    return null;
  if (moving.some((m) => m.section !== r.section)) return null;
  const n = r.node;
  const beside = (x: Node): Drop => {
    const at = t.kids(x.parent, x.section).findIndex((k) => k.id === x.id) + (lower ? 1 : 0);
    return { parent: x.parent, at, row: i, side: lower ? "after" : "before" };
  };
  const inside = (x: Node, at = Number.MAX_SAFE_INTEGER): Drop => ({ parent: x.id, at, row: i, side: "into" });
  const own = new Set(moving.flatMap((m) => t.under(m.id).map((u) => u.id)));
  if (n && own.has(n.id) && moving.length === 1 && n.id !== moving[0]!.id) return null;
  if (!n) return r.section === "front" || r.section === "back" ? { parent: null, at: 0, row: i, side: "into" } : null;
  if (kind === "scene") {
    if (n.kind === "scene") return beside(n);
    if (n.kind === "chapter") return r.shut ? inside(n) : { ...inside(n, 0), side: "after" };
    return null;
  }
  if (kind === "chapter") {
    if (n.kind === "chapter" && (!lower || r.shut || !t.kids(n.id).length)) return beside(n);
    if (n.kind === "chapter") return null;
    if (n.kind === "part") return lower ? inside(n, 0) : beside(n);
    // Over the last scene of a chapter: after that chapter.
    const c = t.chapterOf(n.id);
    if (c && r.last && lower) return { ...beside(c), side: "after" };
    return null;
  }
  if (kind === "part") {
    const top = n.kind === "part" ? n : undefined;
    if (top) return lower ? null : beside(top);
    const c = n.kind === "chapter" ? n : t.chapterOf(n.id);
    if (c && c.parent === null && (n.kind === "chapter" ? !lower || r.last : r.last && lower)) return { ...beside(c) };
    return null;
  }
  if (kind === "note" || kind === "folder") {
    if (own.has(n.id)) return null;
    return n.kind === "folder" && lower ? inside(n) : beside(n);
  }
  return beside(n);
}
