// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import type { Fragment, Node as PNode } from "prosemirror-model";
import { type EditorState, TextSelection, type Transaction } from "prosemirror-state";
import { Mapping, ReplaceStep } from "prosemirror-transform";
import { M } from "./schema";

/** Mark a range as suggested for removal. Text that was itself only suggested simply goes. */
function strikeOut(tr: Transaction, from: number, to: number) {
  const cuts: [number, number][] = [];
  tr.doc.nodesBetween(from, to, (n, pos) => {
    if (n.isInline && n.marks.some((m) => m.type === M.ins)) cuts.push([Math.max(from, pos), Math.min(to, pos + n.nodeSize)]);
  });
  tr.addMark(from, to, M.del!.create());
  for (const [a, b] of cuts.reverse()) tr.delete(a, b);
}

/**
 * Revision marks: rewrite an ordinary edit so that nothing disappears. Removed words stay,
 * struck through; new words are marked. New paragraph breaks are made directly.
 */
export function asSuggestion(tr: Transaction, state: EditorState): Transaction {
  if (!tr.docChanged || tr.getMeta("history$") || tr.getMeta("direct")) return tr;
  if (!tr.steps.every((s) => s instanceof ReplaceStep)) return tr;
  const out = state.tr;
  const forward = state.selection.empty;
  let caret: number | null = null;
  tr.steps.forEach((s, i) => {
    const step = s as ReplaceStep;
    // From this step's coordinates back to the start, then through what was really done.
    const back = tr.mapping.slice(0, i).invert();
    const at = new Mapping([...back.maps, ...out.mapping.maps]);
    const from = at.map(step.from, -1);
    const to = Math.max(from, at.map(step.to, 1));
    const before = out.steps.length;
    if (to > from) strikeOut(out, from, to);
    const end = out.mapping.slice(before).map(to, -1);
    const start = out.mapping.slice(before).map(from, -1);
    if (step.slice.size) {
      const size = out.doc.content.size;
      out.replace(end, end, step.slice);
      const added = out.doc.content.size - size;
      out.removeMark(end, end + added, M.del!);
      out.addMark(end, end + added, M.ins!.create());
      caret = end + added;
    } else {
      // Backspace leaves the caret before the struck text, Delete after it.
      caret = forward && step.from >= state.selection.from ? end : start;
    }
  });
  if (caret !== null) out.setSelection(TextSelection.near(out.doc.resolve(Math.min(caret, out.doc.content.size)), -1));
  // Typing goes on as a suggestion.
  out.setMeta("suggested", true);
  for (const k of ["paste", "uiEvent", "pasted"]) if (tr.getMeta(k) !== undefined) out.setMeta(k, tr.getMeta(k));
  return out.scrollIntoView();
}

export interface Change {
  from: number;
  to: number;
  kind: "ins" | "del";
  text: string;
}
export function changesIn(doc: PNode): Change[] {
  const out: Change[] = [];
  doc.descendants((n, pos) => {
    if (!n.isInline) return;
    const m = n.marks.find((m) => m.type === M.ins || m.type === M.del);
    if (!m) return;
    const kind = m.type === M.ins ? "ins" : "del";
    const text = n.isText ? (n.text ?? "") : "¹";
    const l = out.at(-1);
    if (l && l.kind === kind && l.to === pos) {
      l.to = pos + n.nodeSize;
      l.text += text;
    } else out.push({ from: pos, to: pos + n.nodeSize, kind, text });
  });
  return out;
}

/** Accept or decline suggestions in a range. */
export function settle(tr: Transaction, list: Change[], accept: boolean): Transaction {
  for (const c of [...list].reverse()) {
    if ((c.kind === "ins") === accept) tr.removeMark(c.from, c.to, c.kind === "ins" ? M.ins! : M.del!);
    else tr.delete(c.from, c.to);
  }
  return tr.setMeta("direct", true);
}

export const plainText = (f: Fragment) => f.textBetween(0, f.size, "\n", (n) => (n.type.name === "hard_break" ? "\n" : ""));
