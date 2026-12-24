// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import type { Node as PNode } from "prosemirror-model";
import type { EditorView } from "prosemirror-view";
import { fail, get } from "@/app/store";
import { colorVar } from "@/components/ui/controls";
import { ipc, isError, type Slip } from "@/lib/ipc";
import { hasSpelling } from "@/lib/system";
import { getScroller } from "./now";
import { paint, type Stroke } from "./paint";

/**
 * Spelling and names, painted only on paragraphs near the window. A paragraph is an immutable
 * node, so what was found in it stays true until it is edited.
 */
let slips = new WeakMap<PNode, Slip[]>();
let named = new WeakMap<PNode, Stroke[]>();
let quietUntilChange = false;

export const blockText = (n: PNode) => n.textBetween(0, n.content.size, "", (c) => (c.type.name === "hard_break" ? "\n" : " "));

function visible(view: EditorView): { node: PNode; pos: number }[] {
  const box = getScroller()?.getBoundingClientRect();
  if (!box) return [];
  const own = view.dom.getBoundingClientRect();
  if (own.bottom < box.top || own.top > box.bottom) return [];
  const probe = (y: number) => {
    const at = view.posAtCoords({ left: own.left + Math.min(60, own.width / 2), top: Math.max(own.top + 2, Math.min(own.bottom - 2, y)) });
    return at?.pos;
  };
  const a = probe(box.top - 200) ?? probe(box.top + 4) ?? 0;
  const b = probe(box.bottom + 200) ?? probe(box.bottom - 4) ?? Math.min(view.state.doc.content.size, a + 6000);
  const out: { node: PNode; pos: number }[] = [];
  view.state.doc.nodesBetween(Math.max(0, a - 1), Math.min(view.state.doc.content.size, b + 1), (node, pos) => {
    if (node.isTextblock) out.push({ node, pos });
    return !node.isTextblock;
  });
  return out;
}

const literal = (s: string) => s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&").replace(/['’]/g, "['’]");
let matcher: { cast: unknown; re: RegExp | null; by: Map<string, { id: number; color: string }> } | null = null;
function names() {
  const { cast } = get();
  if (matcher?.cast === cast) return matcher;
  const by = new Map<string, { id: number; color: string }>();
  for (const e of cast)
    for (const n of [e.name, ...e.aliases]) if (n.trim()) by.set(n.trim().replace(/’/g, "'"), { id: e.id, color: e.color });
  const all = [...by.keys()].sort((a, b) => b.length - a.length);
  matcher = {
    cast,
    by,
    re: all.length ? new RegExp(`(?<![\\p{L}\\p{N}])(?:${all.map(literal).join("|")})(?![\\p{L}\\p{N}])`, "gu") : null,
  };
  named = new WeakMap();
  return matcher;
}

export async function look(view: EditorView) {
  if (view.isDestroyed) return;
  const { prefs } = get();
  const blocks = visible(view);
  if (prefs.mentions) {
    const m = names();
    for (const { node, pos } of blocks) {
      let s = named.get(node);
      if (!s) {
        s = [];
        if (m.re)
          for (const x of blockText(node).matchAll(m.re)) {
            const e = m.by.get(x[0].replace(/’/g, "'"));
            if (e)
              s.push({
                from: x.index,
                to: x.index + x[0].length,
                class: "p-name",
                attrs: { style: `--name:${colorVar(e.color)}`, "data-entity": String(e.id) },
              });
          }
        named.set(node, s);
      }
      lay(view, "names", pos, node, s);
    }
  }
  if (!hasSpelling || !prefs.spell || quietUntilChange) return;
  const need = blocks.filter((b) => !slips.has(b.node) && b.node.content.size);
  if (need.length) {
    try {
      const found = await ipc.spellCheck(
        prefs.lang,
        need.map((b) => blockText(b.node)),
      );
      need.forEach((b, i) => void slips.set(b.node, found[i] ?? []));
    } catch (e) {
      // One plain message, then silence until the language or the switch changes.
      quietUntilChange = true;
      if (isError(e)) fail(e);
      return;
    }
  }
  if (view.isDestroyed) return;
  const known = new Set(get().words.map((w) => w.toLowerCase()));
  for (const e of get().cast) for (const n of [e.name, ...e.aliases]) for (const w of n.split(/\s+/)) known.add(w.toLowerCase());
  const { head, empty } = view.state.selection;
  // Ask again where things are: typing went on while the text was being read.
  for (const { node, pos } of visible(view)) {
    const found = slips.get(node);
    if (!found) continue;
    const text = blockText(node);
    const s: Stroke[] = [];
    for (const x of found) {
      const word = text.slice(x.at, x.at + x.len);
      if (known.has(word.toLowerCase()) || known.has(word.replace(/['’]s?$/, "").toLowerCase())) continue;
      const at = pos + 1 + x.at;
      // The word being typed is not wrong yet.
      if (empty && view.hasFocus() && head > at && head <= at + x.len) continue;
      s.push({ from: x.at, to: x.at + x.len, class: "p-spell" });
    }
    lay(view, "spell", pos, node, s);
  }
}
const lay = (view: EditorView, layer: "spell" | "names", pos: number, node: PNode, s: Stroke[]) => {
  const from = pos + 1;
  if (view.state.doc.nodeAt(pos) !== node) return;
  paint(
    view,
    layer,
    s.map((x) => ({ ...x, from: from + x.from, to: from + x.to })),
    [from, from + node.content.size],
  );
};

/** Forget what was found, after the language or the word list changed. */
export function lookAfresh(views: Iterable<EditorView>) {
  slips = new WeakMap();
  named = new WeakMap();
  matcher = null;
  quietUntilChange = false;
  for (const v of views) {
    if (!get().prefs.spell) paint(v, "spell", []);
    paint(v, "names", []);
    void look(v);
  }
}
