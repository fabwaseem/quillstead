// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { baseKeymap, chainCommands, exitCode, setBlockType, toggleMark, wrapIn } from "prosemirror-commands";
import { history, redo, undo } from "prosemirror-history";
import { InputRule, inputRules, undoInputRule } from "prosemirror-inputrules";
import { keymap } from "prosemirror-keymap";
import { type Command, type EditorState, type Plugin, Selection, TextSelection } from "prosemirror-state";
import type { Prefs } from "@/app/store";
import { get } from "@/app/store";
import { M, N } from "./schema";

const QUOTES: Record<Prefs["quotes"], [string, string, string]> = {
  english: ["“", "”", "‘"],
  french: ["«\u00a0", "\u00a0»", "‘"],
  german: ["„", "“", "‚"],
};
const ELIDED = /^(tis|twas|em|til|cause|bout|twere|n)$/i;

/** The right mark for a typed quote, given what stands before it. */
export function quoteFor(typed: string, before: string, style: Prefs["quotes"]): string {
  const [open, close, inner] = QUOTES[style];
  const opening = before === "" || /[\s([{—–“‘„‚«-]$/.test(before);
  if (typed === '"') return opening ? open : close;
  // An apostrophe is always the same mark, whatever the quotes look like.
  return opening ? inner : "’";
}

const smart = (find: RegExp, put: (m: RegExpMatchArray, before: string) => string | null) =>
  new InputRule(find, (state, m, from, to) => {
    if (!get().prefs.smart) return null;
    const $f = state.doc.resolve(from);
    const text = put(m, $f.parent.textBetween(Math.max(0, $f.parentOffset - 1), $f.parentOffset, undefined, " "));
    return text === null ? null : state.tr.insertText(text, from, to);
  });

const rules = inputRules({
  rules: [
    smart(/["']$/, (m, b) => quoteFor(m[0], b, get().prefs.quotes)),
    // 'tis and '90s: the quote just typed was really an apostrophe.
    smart(/‘([A-Za-z]+) $/, (m) => (ELIDED.test(m[1]!) ? `’${m[1]} ` : null)),
    smart(/‘(\d)$/, (m) => `’${m[1]}`),
    smart(/--$/, () => "—"),
    smart(/\.\.\.$/, () => "…"),
    // Three stars or a hash on an empty line make a break.
    new InputRule(/^(\*\*\*|#) $/, (state, _m, from) => {
      const $f = state.doc.resolve(from);
      if ($f.depth !== 1) return null;
      const tr = state.tr.replaceWith($f.before(), $f.after(), [N.scene_break!.create(), N.paragraph!.create()]);
      return tr.setSelection(Selection.near(tr.doc.resolve($f.before() + 2)));
    }),
    new InputRule(/^> $/, (state, _m, from, to) => {
      const tr = state.tr.delete(from, to);
      const $f = tr.doc.resolve(from);
      const r = $f.blockRange();
      return r && $f.depth === 1 ? tr.wrap(r, [{ type: N.blockquote! }]) : null;
    }),
  ],
});

const lineBreak: Command = chainCommands(exitCode, (state, dispatch) => {
  dispatch?.(state.tr.replaceSelectionWith(N.hard_break!.create()).scrollIntoView());
  return true;
});

export const toggleAlign =
  (align: "center" | "right"): Command =>
  (state, dispatch) => {
    const { from, to } = state.selection;
    const tr = state.tr;
    let on = false;
    state.doc.nodesBetween(from, to, (n) => {
      if (n.type === N.paragraph && n.attrs.align !== align) on = true;
    });
    state.doc.nodesBetween(from, to, (n, pos) => {
      if (n.type === N.paragraph) tr.setNodeMarkup(pos, null, { align: on ? align : null });
    });
    dispatch?.(tr);
    return tr.docChanged;
  };
export const toggleHeading: Command = (s, d) =>
  s.selection.$from.parent.type === N.heading ? setBlockType(N.paragraph!)(s, d) : setBlockType(N.heading!)(s, d);
export const toggleQuote: Command = (state, dispatch) => {
  const { $from, $to } = state.selection;
  for (let d = $from.depth; d > 0; d--)
    if ($from.node(d).type === N.blockquote) {
      const quote = $from.node(d);
      dispatch?.(
        state.tr
          .replaceWith($from.before(d), $from.after(d), quote.content)
          .setSelection(TextSelection.near(state.doc.resolve(Math.max(1, $from.pos - 1)))),
      );
      return true;
    }
  void $to;
  return wrapIn(N.blockquote!)(state, dispatch);
};
export const insertBreak: Command = (state, dispatch) => {
  const { $from } = state.selection;
  if ($from.depth !== 1) return false;
  const tr = state.tr.split($from.pos);
  tr.insert(tr.mapping.map($from.pos) - 1, N.scene_break!.create());
  dispatch?.(tr.scrollIntoView());
  return true;
};
export const insertFootnote: Command = (state, dispatch) => {
  const { to } = state.selection;
  dispatch?.(state.tr.insert(to, N.footnote!.create({ text: "" })).scrollIntoView());
  return true;
};
export const mark = (m: "em" | "strong" | "underline" | "strike" | "caps") => toggleMark(M[m]!);

export const marksOn = (s: EditorState): Set<string> => {
  const { from, to, empty, $from } = s.selection;
  if (empty) return new Set((s.storedMarks ?? $from.marks()).map((m) => m.type.name));
  return new Set(
    Object.values(M)
      .filter((m) => s.doc.rangeHasMark(from, to, m))
      .map((m) => m.name),
  );
};

export const editing: Plugin[] = [
  rules,
  keymap({
    Backspace: undoInputRule,
    "Mod-z": undo,
    "Mod-y": redo,
    "Mod-Shift-z": redo,
    "Mod-i": mark("em"),
    "Mod-b": mark("strong"),
    "Mod-u": mark("underline"),
    "Mod-Shift-k": mark("caps"),
    "Mod-Shift-x": mark("strike"),
    "Mod-e": toggleAlign("center"),
    "Mod-Shift-8": toggleQuote,
    "Mod-Shift-9": toggleHeading,
    "Shift-Enter": lineBreak,
  }),
  keymap(baseKeymap),
  history({ depth: 400, newGroupDelay: 600 }),
];
