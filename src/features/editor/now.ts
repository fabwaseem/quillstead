// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import type { EditorView } from "prosemirror-view";
import { create } from "zustand";

/** The editor with the caret, for the toolbar and the side panel. */
export const useNow = create<{
  view: EditorView | null;
  id: number | null;
  /** Moves with every change of text or caret. */
  tick: number;
  /** Follows changes of the text after a short pause, for anything that reads the whole scene. */
  rest: number;
  /** The remark or footnote that was clicked. */
  aside: { kind: "remark"; id: string } | { kind: "note"; pos: number } | null;
}>(() => ({ view: null, id: null, tick: 0, rest: 0, aside: null }));

let timer = 0;
export function moved(changed: boolean) {
  useNow.setState((s) => ({ tick: s.tick + 1 }));
  if (!changed) return;
  clearTimeout(timer);
  timer = window.setTimeout(() => useNow.setState((s) => ({ rest: s.rest + 1 })), 250);
}
export const nowView = () => {
  const v = useNow.getState().view;
  return v && !v.isDestroyed ? v : null;
};

let scroller: HTMLElement | null = null;
export const setScroller = (el: HTMLElement | null) => {
  scroller = el;
};
export const getScroller = () => scroller;

/** Keep the caret where the writer looks: at one height in typewriter mode, otherwise clear of the edges. */
export function keepCaret(view: EditorView, typewriter: boolean) {
  if (!scroller) return;
  const c = view.coordsAtPos(view.state.selection.head);
  const box = scroller.getBoundingClientRect();
  if (typewriter) {
    scroller.scrollTop += c.top - (box.top + box.height * 0.44);
    return;
  }
  const edge = Math.min(72, box.height / 5);
  if (c.bottom > box.bottom - edge) scroller.scrollTop += c.bottom - (box.bottom - edge);
  else if (c.top < box.top + edge) scroller.scrollTop -= box.top + edge - c.top;
}
