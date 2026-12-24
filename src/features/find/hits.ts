// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import type { Node as PNode } from "prosemirror-model";
import type { Query } from "@/lib/ipc";

/** Same rules as `core/find.rs`: straight and curly quotes are one, and only visible text counts. */
export function matcher(q: Query): RegExp {
  const body = q.text
    .replace(/[.*+?^${}()|[\]\\]/g, "\\$&")
    .replace(/['’‘]/g, "['’‘]")
    .replace(/["“”]/g, '["“”]')
    .replace(/ /g, "[ \\u00a0]");
  const a = q.wholeWord ? "(?<![\\p{L}\\p{N}])" : "";
  const b = q.wholeWord ? "(?![\\p{L}\\p{N}])" : "";
  return new RegExp(a + body + b, q.matchCase ? "gu" : "giu");
}

/** Places of every match in a scene, in order. */
export function placesIn(doc: PNode, q: Query): [number, number][] {
  const out: [number, number][] = [];
  if (!q.text) return out;
  const re = matcher(q);
  doc.descendants((b, pos) => {
    if (!b.isTextblock) return true;
    // Where each character of the visible text stands in the document.
    let text = "";
    const at: number[] = [];
    const flush = () => {
      for (const m of text.matchAll(re)) out.push([at[m.index]!, at[m.index + m[0].length - 1]! + 1]);
      text = "";
      at.length = 0;
    };
    b.forEach((c, o) => {
      if (c.type.name === "hard_break") flush();
      else if (c.isText && !c.marks.some((m) => m.type.name === "del"))
        for (let i = 0; i < c.text!.length; i++) {
          text += c.text![i];
          at.push(pos + 1 + o + i);
        }
    });
    flush();
    return false;
  });
  return out;
}
