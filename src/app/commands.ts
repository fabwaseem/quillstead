// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { redo as redoText, undo as undoText } from "prosemirror-history";
import type { EditorView } from "prosemirror-view";
import { saveAll } from "@/features/editor/desk";
import { insertBreak, insertFootnote, mark, toggleAlign, toggleHeading, toggleQuote } from "@/features/editor/keys";
import { nowView, useNow } from "@/features/editor/now";
import { M } from "@/features/editor/schema";
import { readAloud } from "@/features/voice/voice";
import { ipc } from "@/lib/ipc";
import { hasSpelling, hasVoice, isMac, keyText, mod } from "@/lib/system";
import * as a from "./actions";
import { attempt, get, openDialog, say, set, setPref } from "./store";

export interface Command {
  id: string;
  label: string;
  group: "Book" | "View" | "Write" | "Structure" | "Tools" | "Program";
  keys?: string;
  /** Works without a book. */
  always?: boolean;
  run: () => void;
}

const inEditor = (f: (v: EditorView) => void) => () => {
  const v = nowView();
  if (!v) return void say({ tone: "info", text: "Put the caret in the text first." });
  f(v);
  v.focus();
};

export function toggleFocus(on = !get().focus) {
  set({ focus: on, ...(on ? { view: "write" as const } : {}) });
  void import("@tauri-apps/api/window").then(({ getCurrentWindow }) => getCurrentWindow().setFullscreen(on)).catch(() => {});
}

export function addRemark() {
  const v = nowView();
  if (!v) return void say({ tone: "info", text: "Select the words your comment is about." });
  let { from, to } = v.state.selection;
  if (from === to) {
    // Without a selection the word at the caret will do.
    const $p = v.state.selection.$from;
    const t = $p.parent.textBetween(0, $p.parent.content.size, undefined, " ");
    let [x, y] = [$p.parentOffset, $p.parentOffset];
    while (x > 0 && /[\p{L}\p{N}'’]/u.test(t[x - 1]!)) x--;
    while (y < t.length && /[\p{L}\p{N}'’]/u.test(t[y]!)) y++;
    from = $p.start() + x;
    to = $p.start() + y;
  }
  if (from === to) return void say({ tone: "info", text: "Select the words your comment is about." });
  const id = crypto.randomUUID().slice(0, 8);
  v.dispatch(v.state.tr.addMark(from, to, M.comment!.create({ id, text: "", at: Date.now(), done: false })).setMeta("direct", true));
  useNow.setState({ aside: { kind: "remark", id } });
  set({ panel: "remarks", focus: false });
}

export const COMMANDS: Command[] = [
  { id: "new-book", label: "New book…", group: "Book", always: true, run: () => openDialog({ type: "new-book" }) },
  { id: "open", label: "Open a book…", group: "Book", keys: "Ctrl+O", always: true, run: () => void a.chooseBook() },
  {
    id: "import",
    label: "Import a manuscript…",
    group: "Book",
    keys: "Ctrl+Shift+O",
    always: true,
    run: () => openDialog({ type: "import" }),
  },
  { id: "returned", label: "Take in an editor’s copy…", group: "Book", run: () => openDialog({ type: "returned" }) },
  {
    id: "save",
    label: "Save now",
    group: "Book",
    keys: "Ctrl+S",
    run: () => void saveAll().then((ok) => ok && say({ tone: "good", text: "Saved. Quillstead also does this by itself as you type." })),
  },
  { id: "details", label: "Book details…", group: "Book", run: () => openDialog({ type: "details" }) },
  { id: "goals", label: "Goals and deadline…", group: "Book", run: () => openDialog({ type: "goals" }) },
  { id: "backups", label: "Backups…", group: "Book", run: () => openDialog({ type: "backups" }) },
  { id: "print", label: "Print the manuscript…", group: "Book", keys: "Ctrl+P", run: () => void a.printManuscript() },
  { id: "close-book", label: "Close the book", group: "Book", keys: "Ctrl+W", run: () => void a.closeBook() },

  { id: "write", label: "Write", group: "View", keys: "Ctrl+1", run: () => a.show("write") },
  { id: "cards", label: "Corkboard", group: "View", keys: "Ctrl+2", run: () => a.show("cards") },
  { id: "outline", label: "Outline", group: "View", keys: "Ctrl+3", run: () => a.show("outline") },
  { id: "cast", label: "Characters, places and threads", group: "View", keys: "Ctrl+4", run: () => a.show("cast") },
  { id: "continuity", label: "Continuity: look for slips", group: "View", keys: "Ctrl+5", run: () => a.show("continuity") },
  { id: "record", label: "Writing record", group: "View", keys: "Ctrl+6", run: () => a.show("record") },
  { id: "book", label: "Make the book", group: "View", keys: "Ctrl+7", run: () => a.show("book") },
  { id: "focus", label: "Focus mode", group: "View", keys: isMac ? "Ctrl+Alt+F" : "F11", run: () => toggleFocus() },
  {
    id: "typewriter",
    label: "Typewriter scrolling",
    group: "View",
    keys: "Ctrl+Shift+T",
    run: () => setPref("typewriter", !get().prefs.typewriter),
  },
  {
    id: "one-paragraph",
    label: "Light only the current paragraph",
    group: "View",
    keys: "Ctrl+Shift+L",
    run: () => setPref("focusPara", !get().prefs.focusPara),
  },
  { id: "binder", label: "Show or hide the binder", group: "View", keys: "Ctrl+Shift+B", run: () => set((s) => ({ binder: !s.binder })) },
  {
    id: "panel",
    label: "Show or hide the side panel",
    group: "View",
    keys: "Ctrl+\\",
    run: () => set((s) => ({ panel: s.panel ? null : "notes" })),
  },
  { id: "scope-scene", label: "Show one scene", group: "View", run: () => set({ scope: "scene" }) },
  { id: "scope-chapter", label: "Show the chapter", group: "View", run: () => set({ scope: "chapter" }) },
  { id: "scope-all", label: "Show the whole book", group: "View", run: () => set({ scope: "all" }) },

  { id: "italic", label: "Italic", group: "Write", keys: "Ctrl+I", run: inEditor((v) => mark("em")(v.state, v.dispatch)) },
  { id: "bold", label: "Bold", group: "Write", keys: "Ctrl+B", run: inEditor((v) => mark("strong")(v.state, v.dispatch)) },
  { id: "underline", label: "Underline", group: "Write", keys: "Ctrl+U", run: inEditor((v) => mark("underline")(v.state, v.dispatch)) },
  { id: "caps", label: "Small capitals", group: "Write", keys: "Ctrl+Shift+K", run: inEditor((v) => mark("caps")(v.state, v.dispatch)) },
  { id: "strike", label: "Strikethrough", group: "Write", keys: "Ctrl+Shift+X", run: inEditor((v) => mark("strike")(v.state, v.dispatch)) },
  {
    id: "centre",
    label: "Centre the paragraph",
    group: "Write",
    keys: "Ctrl+E",
    run: inEditor((v) => toggleAlign("center")(v.state, v.dispatch)),
  },
  { id: "right", label: "Align the paragraph right", group: "Write", run: inEditor((v) => toggleAlign("right")(v.state, v.dispatch)) },
  {
    id: "quote",
    label: "Set as a quotation or letter",
    group: "Write",
    keys: "Ctrl+Shift+8",
    run: inEditor((v) => toggleQuote(v.state, v.dispatch)),
  },
  { id: "heading", label: "Subheading", group: "Write", keys: "Ctrl+Shift+9", run: inEditor((v) => toggleHeading(v.state, v.dispatch)) },
  { id: "break", label: "Insert a scene break", group: "Write", run: inEditor((v) => insertBreak(v.state, v.dispatch)) },
  {
    id: "footnote",
    label: "Add a footnote",
    group: "Write",
    keys: "Ctrl+Shift+F",
    run: inEditor((v) => {
      const at = v.state.selection.to;
      insertFootnote(v.state, v.dispatch);
      useNow.setState({ aside: { kind: "note", pos: at } });
      set({ panel: "remarks", focus: false });
    }),
  },
  { id: "remark", label: "Add a comment", group: "Write", keys: "Ctrl+Shift+M", run: addRemark },
  {
    id: "suggest",
    label: "Revision marks",
    group: "Write",
    keys: "Ctrl+Shift+E",
    run: () => {
      const on = !get().suggest;
      set({ suggest: on });
      say({
        tone: "info",
        text: on ? "Revision marks are on. Nothing you delete disappears until you accept it." : "Revision marks are off.",
      });
    },
  },
  { id: "undo-text", label: "Undo typing", group: "Write", keys: "Ctrl+Z", run: inEditor((v) => undoText(v.state, v.dispatch)) },
  { id: "redo-text", label: "Redo typing", group: "Write", keys: "Ctrl+Y", run: inEditor((v) => redoText(v.state, v.dispatch)) },

  { id: "new-scene", label: "New scene", group: "Structure", keys: "Ctrl+Enter", run: () => void a.addNode("scene") },
  { id: "new-chapter", label: "New chapter", group: "Structure", keys: "Ctrl+Shift+Enter", run: () => void a.addNode("chapter") },
  { id: "new-part", label: "New part", group: "Structure", run: () => void a.addNode("part") },
  { id: "new-note", label: "New note", group: "Structure", keys: "Ctrl+Shift+N", run: () => void a.addNode("note", { into: null }) },
  { id: "split", label: "Split the scene at the caret", group: "Structure", keys: "Ctrl+Alt+Enter", run: () => void a.splitHere() },
  { id: "join", label: "Join with the scene before", group: "Structure", keys: "Ctrl+Alt+J", run: a.joinBefore },
  { id: "next-scene", label: "Next scene", group: "Structure", keys: "Ctrl+Alt+PageDown", run: () => a.step(1) },
  { id: "previous-scene", label: "Previous scene", group: "Structure", keys: "Ctrl+Alt+PageUp", run: () => a.step(-1) },
  { id: "undo-binder", label: "Undo the last binder change", group: "Structure", keys: "Ctrl+Alt+Z", run: () => void a.undoStep(false) },
  { id: "redo-binder", label: "Redo the binder change", group: "Structure", keys: "Ctrl+Alt+Y", run: () => void a.undoStep(true) },

  {
    id: "find",
    label: "Find in the book",
    group: "Tools",
    keys: "Ctrl+F",
    run: () => {
      set({ find: true });
      setTimeout(() => document.querySelector<HTMLInputElement>("[data-find]")?.select(), 0);
    },
  },
  { id: "snapshot", label: "Take a snapshot of this scene", group: "Tools", keys: "Ctrl+Shift+S", run: () => void a.takeSnapshot() },
  { id: "snapshot-all", label: "Take a snapshot of every scene…", group: "Tools", run: () => openDialog({ type: "snapshot-all" }) },
  {
    id: "backup",
    label: "Back up now",
    group: "Tools",
    run: () =>
      void attempt(ipc.backupNow("manual")).then((b) => b && say({ tone: "good", text: "Backed up. You will find it in Backups." })),
  },
  {
    id: "checks",
    label: hasSpelling ? "Spelling and repeated words" : "Repeated words",
    group: "Tools",
    keys: "F7",
    run: () => set({ panel: "checks", focus: false }),
  },
  ...(hasVoice ? [{ id: "read", label: "Read aloud, or stop", group: "Tools" as const, keys: "F8", run: () => void readAloud() }] : []),

  {
    id: "palette",
    label: "Search commands and scenes",
    group: "Program",
    keys: "Ctrl+K",
    always: true,
    run: () => set((s) => ({ palette: !s.palette })),
  },
  {
    id: "shortcuts",
    label: "Keyboard shortcuts",
    group: "Program",
    keys: "F1",
    always: true,
    run: () => openDialog({ type: "shortcuts" }),
  },
  { id: "settings", label: "Settings", group: "Program", keys: "Ctrl+,", always: true, run: () => openDialog({ type: "settings" }) },
  {
    id: "quit",
    label: isMac ? "Quit Quillstead" : "Exit",
    group: "Program",
    keys: isMac ? "Ctrl+Q" : "Alt+F4",
    always: true,
    run: () => void a.quit(),
  },
];
const by = new Map(COMMANDS.map((c) => [c.id, c]));

export const keysOf = (id: string) => {
  const k = by.get(id)?.keys;
  return k && keyText(k);
};
export function run(id: string) {
  const c = by.get(id);
  if (c && (c.always || get().project)) c.run();
}

/** Handled by the editor itself while the caret is in the text. */
const TEXT = new Set(["italic", "bold", "underline", "caps", "strike", "centre", "quote", "heading", "undo-text", "redo-text"]);

const NAMES: Record<string, string> = { Enter: "Enter", PageDown: "PageDown", PageUp: "PageUp", ",": ",", "\\": "\\" };
function chord(e: KeyboardEvent) {
  const digit = /^Digit(\d)$/.exec(e.code)?.[1];
  // Option changes the letter a Mac reports, so the key itself is read.
  const letter = isMac && e.altKey ? /^Key([A-Z])$/.exec(e.code)?.[1] : undefined;
  const k = digit ?? letter ?? NAMES[e.key] ?? (e.key.length === 1 ? e.key.toUpperCase() : e.key);
  return `${mod(e) ? "Ctrl+" : ""}${e.altKey ? "Alt+" : ""}${e.shiftKey ? "Shift+" : ""}${k}`;
}
const byKeys = new Map(
  COMMANDS.filter((c) => c.keys && c.id !== "quit").map((c) => [c.keys!.replace("Ctrl+Shift+Alt", "Ctrl+Alt+Shift"), c]),
);

export function onKey(e: KeyboardEvent) {
  const s = get();
  if (e.key === "Escape" && s.focus && !s.dialog && !s.palette && !e.defaultPrevented) return toggleFocus(false);
  const c = byKeys.get(chord(e));
  if (!c) {
    // The browser's own reload, print, zoom and history keys have no place in a writing program.
    if ((mod(e) && /^[rgpjuhds+=-]$/i.test(e.key)) || e.key === "F5" || e.key === "F3" || (e.altKey && /^Arrow(Left|Right)$/.test(e.key)))
      e.preventDefault();
    return;
  }
  const el = e.target as HTMLElement;
  const editor = !!el.closest?.(".ProseMirror");
  const field = !editor && /^(INPUT|TEXTAREA)$/.test(el.tagName);
  if (TEXT.has(c.id)) {
    if (!editor && !field && (c.id === "undo-text" || c.id === "redo-text")) {
      e.preventDefault();
      if (s.project && !s.dialog) void a.undoStep(c.id === "redo-text");
    }
    return;
  }
  if (e.defaultPrevented && c.id !== "new-scene") return;
  if (s.dialog && c.id !== "palette") {
    e.preventDefault();
    return;
  }
  if (!c.always && !s.project) return;
  e.preventDefault();
  e.stopPropagation();
  c.run();
}
