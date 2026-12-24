// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { type EditorState, Selection, TextSelection } from "prosemirror-state";
import { Decoration, DecorationSet, EditorView } from "prosemirror-view";
import { useEffect, useRef } from "react";
import { onSeek, seeking, select, step, takeSeek } from "@/app/actions";
import { get, set, useApp } from "@/app/store";
import { countWords } from "@/lib/words";
import { onReplaced, openSheet, type Sheet, touched } from "./desk";
import { look } from "./look";
import { keepCaret, moved, useNow } from "./now";
import { M } from "./schema";
import { asSuggestion } from "./suggest";

let calm = 0;
/** The tools step back while words arrive. */
function writing() {
  if (!get().prefs.dim || calm) return;
  document.documentElement.dataset.writing = "true";
  calm = 1;
}
export function awake() {
  if (!calm) return;
  calm = 0;
  delete document.documentElement.dataset.writing;
}

const long = (s: EditorState) => s.doc.childCount > 400;
const blank = (s: EditorState) => s.doc.childCount === 1 && s.doc.firstChild!.isTextblock && s.doc.firstChild!.content.size === 0;

function hereBlock(s: EditorState) {
  if (!get().prefs.focusPara) return DecorationSet.empty;
  const { $from, $to } = s.selection;
  if (!$from.depth) return DecorationSet.empty;
  const out: Decoration[] = [];
  s.doc.nodesBetween($from.before(1), $to.after(1), (n, pos) => {
    out.push(Decoration.node(pos, pos + n.nodeSize, { class: "here" }));
    return false;
  });
  return DecorationSet.create(s.doc, out);
}

function landed(view: EditorView, id: number) {
  const s = takeSeek(id);
  if (!s) return;
  if (s.at !== null) {
    const { doc } = view.state;
    const sel =
      s.at === "start"
        ? Selection.atStart(doc)
        : s.at === "end"
          ? Selection.atEnd(doc)
          : TextSelection.near(doc.resolve(Math.min(s.at, doc.content.size)));
    view.dispatch(view.state.tr.setSelection(sel));
    view.focus();
    // The slots around it take their real heights first.
    setTimeout(() => !view.isDestroyed && keepCaret(view, get().prefs.typewriter), 60);
  }
  s.then?.(view);
}

function mount(host: HTMLElement, s: Sheet, label: string): EditorView {
  let timer = 0;
  const lookSoon = (ms: number) => {
    clearTimeout(timer);
    timer = window.setTimeout(() => void look(view), ms);
  };
  const view: EditorView = new EditorView(host, {
    state: s.state,
    attributes: (st) => ({
      class: `${long(st) ? "long " : ""}${blank(st) ? "blank" : ""}`,
      role: "textbox",
      "aria-multiline": "true",
      "aria-label": label,
      spellcheck: "false",
    }),
    decorations: hereBlock,
    dispatchTransaction(raw) {
      const tr = get().suggest ? asSuggestion(raw, view.state) : raw;
      if (raw.getMeta("paste")) {
        let words = 0;
        for (const st of raw.steps) {
          const slice = (st as { slice?: { content: { size: number; textBetween(a: number, b: number, sep: string): string } } }).slice;
          if (slice) words += countWords(slice.content.textBetween(0, slice.content.size, " "));
        }
        s.pasted += words;
      }
      s.state = view.state.apply(tr);
      view.updateState(s.state);
      if (tr.docChanged) {
        touched(s);
        lookSoon(450);
        if (view.hasFocus()) writing();
      }
      if (useNow.getState().view === view && (tr.docChanged || tr.selectionSet || tr.storedMarksSet)) moved(tr.docChanged);
    },
    handleScrollToSelection(v) {
      keepCaret(v, get().prefs.typewriter);
      return true;
    },
    handleDOMEvents: {
      focus: () => {
        useNow.setState((n) => ({ view, id: s.id, tick: n.tick + 1, rest: n.rest + 1, aside: null }));
        if (get().here !== s.id) set({ here: s.id, sel: [s.id] });
      },
    },
    handleKeyDown(v, e) {
      // Beside a footnote mark the browser loses track of the line, and Home does nothing.
      const { $head, anchor } = v.state.selection;
      if (e.key === "Home" && !e.ctrlKey && !e.metaKey && !e.altKey && ($head.nodeBefore ?? $head.nodeAfter)?.type.name === "footnote") {
        const at = v.coordsAtPos($head.pos, -1);
        const box = (v.nodeDOM($head.before()) as HTMLElement).getBoundingClientRect();
        const to = v.posAtCoords({ left: box.left + 2, top: (at.top + at.bottom) / 2 })?.pos;
        if (to === undefined) return false;
        const head = Math.max($head.start(), to);
        v.dispatch(v.state.tr.setSelection(TextSelection.create(v.state.doc, e.shiftKey ? anchor : head, head)).scrollIntoView());
        return true;
      }
      if (e.ctrlKey || e.altKey || e.metaKey || e.shiftKey) return false;
      const { selection: sel, doc } = v.state;
      if (!sel.empty) return false;
      // The caret walks from scene to scene as if the book were one text.
      if ((e.key === "ArrowDown" || e.key === "ArrowRight") && sel.$head.index(0) === doc.childCount - 1) {
        if (e.key === "ArrowRight" ? sel.eq(Selection.atEnd(doc)) : v.endOfTextblock("down") && sel.$head.after(1) === doc.content.size) {
          step(1);
          return true;
        }
      }
      if ((e.key === "ArrowUp" || e.key === "ArrowLeft") && sel.$head.index(0) === 0) {
        if (e.key === "ArrowLeft" ? sel.eq(Selection.atStart(doc)) : v.endOfTextblock("up")) {
          step(-1);
          return true;
        }
      }
      return false;
    },
    handleClickOn(_v, _pos, node, pos) {
      if (node.type.name !== "footnote") return false;
      useNow.setState({ aside: { kind: "note", pos } });
      set({ panel: "remarks", focus: false });
      return false;
    },
    handleClick(v, pos) {
      const m = v.state.doc
        .resolve(pos)
        .marks()
        .find((m) => m.type === M.comment);
      if (m) useNow.setState({ aside: { kind: "remark", id: m.attrs.id } });
      return false;
    },
  });
  s.view = view;
  lookSoon(250);
  return view;
}

export function SceneEditor({ id, label, onReady }: { id: number; label: string; onReady?: () => void }) {
  const host = useRef<HTMLDivElement>(null);
  const focusPara = useApp((s) => s.prefs.focusPara);
  const ready = useRef(onReady);
  ready.current = onReady;
  // biome-ignore lint/correctness/useExhaustiveDependencies: the label only names the editor
  useEffect(() => {
    let gone = false;
    let view: EditorView | null = null;
    let s: Sheet | null = null;
    const offs: (() => void)[] = [];
    void openSheet(id).then(
      (sheet) => {
        if (gone || !host.current) return;
        s = sheet;
        view = mount(host.current, sheet, label);
        ready.current?.();
        landed(view, id);
        offs.push(onSeek(() => seeking() === id && view && landed(view, id)));
        offs.push(onReplaced(id, () => void (view && look(view))));
      },
      () => {},
    );
    return () => {
      gone = true;
      for (const f of offs) f();
      if (useNow.getState().view === view) useNow.setState({ view: null, id: null });
      if (s && s.view === view) s.view = null;
      view?.destroy();
    };
  }, [id]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: repaint when the switch changes
  useEffect(() => {
    const v = useNow.getState().view;
    if (v && !v.isDestroyed && host.current?.contains(v.dom)) v.setProps({ decorations: (st) => hereBlock(st) });
  }, [focusPara]);
  return <div ref={host} />;
}

export { select };
