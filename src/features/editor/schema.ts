// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { type DOMOutputSpec, type Mark, Schema } from "prosemirror-model";

/** Must match `src-tauri/src/core/doc.rs`. */
export const schema = new Schema({
  nodes: {
    doc: { content: "block+" },
    paragraph: {
      group: "block",
      content: "inline*",
      attrs: { align: { default: null } },
      parseDOM: [
        {
          tag: "p",
          getAttrs: (d) => {
            const a = (d as HTMLElement).style.textAlign;
            return { align: a === "center" || a === "right" ? a : null };
          },
        },
      ],
      toDOM: (n): DOMOutputSpec => (n.attrs.align ? ["p", { style: `text-align:${n.attrs.align}`, class: "set-apart" }, 0] : ["p", 0]),
    },
    heading: {
      group: "block",
      content: "inline*",
      attrs: { level: { default: 1 } },
      defining: true,
      parseDOM: [1, 2, 3, 4, 5, 6].map((l) => ({ tag: `h${l}`, attrs: { level: 1 } })),
      toDOM: (): DOMOutputSpec => ["h4", 0],
    },
    blockquote: {
      group: "block",
      content: "paragraph+",
      defining: true,
      parseDOM: [{ tag: "blockquote" }],
      toDOM: (): DOMOutputSpec => ["blockquote", 0],
    },
    scene_break: {
      group: "block",
      parseDOM: [{ tag: "hr" }],
      toDOM: (): DOMOutputSpec => ["hr"],
    },
    text: { group: "inline" },
    hard_break: { inline: true, group: "inline", selectable: false, parseDOM: [{ tag: "br" }], toDOM: (): DOMOutputSpec => ["br"] },
    footnote: {
      inline: true,
      group: "inline",
      atom: true,
      attrs: { text: { default: "" } },
      parseDOM: [{ tag: "sup[data-note]", getAttrs: (d) => ({ text: (d as HTMLElement).dataset.note ?? "" }) }],
      toDOM: (n): DOMOutputSpec => ["sup", { "data-note": n.attrs.text, class: "fn" }],
    },
  },
  marks: {
    comment: {
      attrs: { id: {}, text: { default: "" }, at: { default: 0 }, done: { default: false } },
      inclusive: false,
      excludes: "",
      parseDOM: [],
      toDOM: (m): DOMOutputSpec => ["span", { class: m.attrs.done ? "remark done" : "remark", "data-remark": m.attrs.id }, 0],
    },
    ins: { inclusive: true, excludes: "del", parseDOM: [{ tag: "ins" }], toDOM: (): DOMOutputSpec => ["ins", 0] },
    del: { inclusive: false, excludes: "ins", parseDOM: [{ tag: "del" }], toDOM: (): DOMOutputSpec => ["del", 0] },
    em: { parseDOM: [{ tag: "i" }, { tag: "em" }, { style: "font-style=italic" }], toDOM: (): DOMOutputSpec => ["em", 0] },
    strong: {
      parseDOM: [
        { tag: "strong" },
        { tag: "b", getAttrs: (d) => (d as HTMLElement).style.fontWeight !== "normal" && null },
        { style: "font-weight", getAttrs: (v) => /^(bold|[6-9]00)$/.test(v as string) && null },
      ],
      toDOM: (): DOMOutputSpec => ["strong", 0],
    },
    underline: { parseDOM: [{ tag: "u" }], toDOM: (): DOMOutputSpec => ["u", 0] },
    strike: { parseDOM: [{ tag: "s" }, { tag: "strike" }], toDOM: (): DOMOutputSpec => ["s", 0] },
    caps: { parseDOM: [{ style: "font-variant-caps=small-caps" }], toDOM: (): DOMOutputSpec => ["span", { class: "caps" }, 0] },
  },
});

export const N = schema.nodes;
export const M = schema.marks;
export const hasMark = (marks: readonly Mark[], name: string) => marks.some((m) => m.type.name === name);
