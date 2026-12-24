// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { Plugin, PluginKey } from "prosemirror-state";
import { Decoration, DecorationSet, type EditorView } from "prosemirror-view";

/** Coloured layers over the text that follow edits. One plugin each, so they never disturb one another. */
const LAYERS = ["spell", "echo", "find", "voice", "names", "flash"] as const;
export type Layer = (typeof LAYERS)[number];
export interface Stroke {
  from: number;
  to: number;
  class: string;
  attrs?: Record<string, string>;
}
interface Paint {
  strokes: Stroke[];
  /** Repaint only this stretch. */
  within?: [number, number];
}
const keys = Object.fromEntries(LAYERS.map((l) => [l, new PluginKey<DecorationSet>(l)])) as Record<Layer, PluginKey<DecorationSet>>;

export const paintPlugins = LAYERS.map(
  (l) =>
    new Plugin<DecorationSet>({
      key: keys[l],
      state: {
        init: () => DecorationSet.empty,
        apply(tr, old) {
          const p = tr.getMeta(keys[l]) as Paint | undefined;
          const now = tr.docChanged && old !== DecorationSet.empty ? old.map(tr.mapping, tr.doc) : old;
          if (!p) return now;
          const made = p.strokes.map((s) => Decoration.inline(s.from, s.to, { class: s.class, ...s.attrs }, s.attrs));
          if (p.within) return now.remove(now.find(p.within[0], p.within[1])).add(tr.doc, made);
          return made.length ? DecorationSet.create(tr.doc, made) : DecorationSet.empty;
        },
      },
      props: { decorations: (s) => keys[l].getState(s) },
    }),
);

export function paint(view: EditorView, layer: Layer, strokes: Stroke[], within?: [number, number]) {
  if (view.isDestroyed) return;
  const now = keys[layer].getState(view.state);
  if (!strokes.length && (!now || now === DecorationSet.empty)) return;
  view.dispatch(view.state.tr.setMeta(keys[layer], { strokes, within }).setMeta("addToHistory", false));
}
export const strokesAt = (view: EditorView, layer: Layer, pos: number) => keys[layer].getState(view.state)?.find(pos, pos) ?? [];
