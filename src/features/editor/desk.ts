// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { Fragment, Node as PNode, type Slice } from "prosemirror-model";
import { EditorState } from "prosemirror-state";
import type { EditorView } from "prosemirror-view";
import { get, say, set } from "@/app/store";
import { type AppError, ipc, isError } from "@/lib/ipc";
import { countWords } from "@/lib/words";
import { editing } from "./keys";
import { paintPlugins } from "./paint";
import { N, schema } from "./schema";

/**
 * Every scene that was opened since the book was, with its undo history, and the only path by
 * which text reaches the drive. A scene stays here until Rust confirms the save.
 */
export interface Sheet {
  id: number;
  state: EditorState;
  view: EditorView | null;
  rev: number;
  /** The document as last confirmed on the drive. */
  safe: PNode;
  pasted: number;
  /** When the first unsaved change was made. */
  since: number;
  timer: number;
  saving: Promise<void> | null;
  tries: number;
  words: number;
}

const sheets = new Map<number, Sheet>();
const waiting = new Map<number, Promise<Sheet>>();
const listeners = new Map<number, Set<() => void>>();
/** Changes when a book is opened or closed, so late answers for the old one are dropped. */
let era = 0;

export const sheet = (id: number) => sheets.get(id);
export const allSheets = () => sheets.values();

/** Told when a scene's text was replaced from outside its editor. */
export function onReplaced(id: number, f: () => void) {
  const s = listeners.get(id) ?? new Set();
  s.add(f);
  listeners.set(id, s);
  return () => void s.delete(f);
}

const freshState = (doc: PNode) => EditorState.create({ schema, doc, plugins: [...editing, ...paintPlugins] });

export function readDoc(json: string): PNode {
  const d = PNode.fromJSON(schema, JSON.parse(json));
  // Repairs small structural faults from old files instead of refusing to open the scene.
  try {
    d.check();
    return d;
  } catch {
    const kids: PNode[] = [];
    d.descendants((n) => {
      if (n.isTextblock) kids.push(N.paragraph!.create(null, n.content));
      return !n.isTextblock;
    });
    return N.doc!.create(null, kids.length ? kids : N.paragraph!.create());
  }
}

let batch: { ids: number[]; go: Promise<Map<number, { doc: string; rev: number }>> } | null = null;
/** Scenes scrolled into view together are fetched together. */
function fetchDoc(id: number) {
  if (!batch) {
    const ids: number[] = [];
    batch = {
      ids,
      go: Promise.resolve().then(async () => {
        batch = null;
        return new Map((await ipc.sceneDocs(ids)).map((d) => [d.id, d]));
      }),
    };
  }
  batch.ids.push(id);
  return batch.go.then((m) => m.get(id));
}

export function openSheet(id: number): Promise<Sheet> {
  const s = sheets.get(id);
  if (s) return Promise.resolve(s);
  const w = waiting.get(id);
  if (w) return w;
  const mine = era;
  const p = fetchDoc(id).then((d) => {
    waiting.delete(id);
    if (!d || mine !== era) throw new Error("scene is gone");
    const doc = readDoc(d.doc);
    const made: Sheet = {
      id,
      state: freshState(doc),
      view: null,
      rev: d.rev,
      safe: doc,
      pasted: 0,
      since: 0,
      timer: 0,
      saving: null,
      tries: 0,
      words: get().nodes.get(id)?.words ?? 0,
    };
    sheets.set(id, made);
    trim();
    return made;
  });
  p.catch(() => waiting.delete(id));
  waiting.set(id, p);
  return p;
}

/** Forget the text of scenes long out of sight, never of unsaved ones. */
function trim() {
  if (sheets.size <= 80) return;
  for (const [id, s] of sheets) {
    if (sheets.size <= 60) break;
    if (!s.view && s.state.doc === s.safe && !s.saving) sheets.delete(id);
  }
}

const QUICK = 250;
const LATEST = 900;

/** Called for every change to a scene. */
export function touched(s: Sheet) {
  if (s.state.doc === s.safe) return;
  const now = performance.now();
  if (!s.since) s.since = now;
  if (get().save.state === "saved") set({ save: { state: "waiting" } });
  // Turning a very long scene into JSON takes a moment, so those wait for a real pause.
  const slow = s.state.doc.content.size > 250_000 ? 5 : 1;
  const left = Math.max(0, s.since + LATEST * slow - now);
  clearTimeout(s.timer);
  s.timer = window.setTimeout(() => void flush(s), Math.min(QUICK * slow, left));
}

async function flush(s: Sheet): Promise<void> {
  clearTimeout(s.timer);
  if (s.saving) {
    await s.saving;
    if (s.state.doc !== s.safe) return flush(s);
    return;
  }
  const doc = s.state.doc;
  if (doc === s.safe) return;
  const mine = era;
  const pasted = s.pasted;
  s.pasted = 0;
  s.since = 0;
  const json = JSON.stringify(doc.toJSON());
  s.saving = ipc
    .sceneSave(s.id, json, s.rev, pasted)
    .then((r) => {
      if (mine !== era) return;
      s.rev = r.rev;
      s.safe = doc;
      s.words = r.words;
      if (s.tries) {
        s.tries = 0;
        void ipc.recoveryClear(get().project?.uid ?? "", s.id);
        say({ tone: "good", text: "Saving works again. Everything is in the book file." });
      }
      set((st) => {
        const n = st.nodes.get(s.id);
        if (!n) return { today: r.today };
        const nodes = new Map(st.nodes).set(s.id, { ...n, words: r.words, modified: r.modified, rev: r.rev });
        return { nodes, today: r.today };
      });
    })
    .catch(async (e: unknown) => {
      if (mine !== era) return;
      s.pasted += pasted;
      s.tries++;
      const err = isError(e)
        ? e
        : ({ code: "?", message: "The scene could not be saved.", hint: "Your words are still on screen." } as AppError);
      let hint = err.hint;
      if (s.tries === 1 || s.tries % 5 === 0) {
        // The book file cannot take it, so put the text somewhere that can.
        try {
          await ipc.recoveryWrite(get().project?.uid ?? "", s.id, json);
          hint += " A copy of this scene is kept on this computer and will be offered when you next open the book.";
        } catch {
          hint += " Copy your latest text somewhere safe before closing.";
        }
      }
      set({ save: { state: "failed", why: err.message, hint } });
      s.timer = window.setTimeout(() => void flush(s), Math.min(15_000, 1500 * s.tries));
    })
    .finally(() => {
      s.saving = null;
      if (mine !== era || s.tries) return;
      if (s.state.doc !== s.safe) touched(s);
      else if ([...sheets.values()].every((x) => x.state.doc === x.safe)) set({ save: { state: "saved" } });
    });
  return s.saving;
}

/** Put everything on the drive now. False if something could not be saved. */
export async function saveAll(): Promise<boolean> {
  // Somebody may type on while the drive works, so look again before saying it is done.
  for (let i = 0; i < 12; i++) {
    await Promise.all([...sheets.values()].map(flush));
    const all = [...sheets.values()];
    if (all.every((s) => s.state.doc === s.safe)) return true;
    if (all.some((s) => s.tries)) return false;
  }
  return false;
}
export const unsaved = () => [...sheets.values()].filter((s) => s.state.doc !== s.safe).length;

/** Text changed in Rust (replace all, undo, restore): load it again. */
export async function reload(ids: number[]) {
  const open = ids.filter((i) => sheets.has(i));
  if (!open.length) return;
  for (const d of await ipc.sceneDocs(open)) {
    const s = sheets.get(d.id);
    if (!s) continue;
    clearTimeout(s.timer);
    const doc = readDoc(d.doc);
    s.rev = d.rev;
    s.safe = doc;
    s.pasted = 0;
    s.since = 0;
    s.state = freshState(doc);
    if (s.view && !s.view.isDestroyed) s.view.updateState(s.state);
    for (const f of listeners.get(d.id) ?? []) f();
  }
}
export function dropSheets(ids?: number[]) {
  if (ids) {
    for (const i of ids) {
      clearTimeout(sheets.get(i)?.timer);
      sheets.delete(i);
    }
    return;
  }
  era++;
  for (const s of sheets.values()) clearTimeout(s.timer);
  sheets.clear();
  waiting.clear();
}

/** The two halves of a scene cut at the caret. */
export function halves(s: Sheet): [string, string] | null {
  const { doc, selection } = s.state;
  const at = selection.from;
  const a = doc.slice(0, at);
  const b = doc.slice(at, doc.content.size);
  const whole = (x: Slice, start: boolean) => {
    const kids: PNode[] = [];
    x.content.forEach((n) => void kids.push(n));
    const blank = (n?: PNode) => !!n && n.type !== N.scene_break && n.content.size === 0;
    while (kids.length > 1 && blank(start ? kids.at(-1) : kids[0])) start ? kids.pop() : kids.shift();
    return N.doc!.create(null, Fragment.from(kids.length ? kids : N.paragraph!.create()));
  };
  const [x, y] = [whole(a, true), whole(b, false)];
  if (!x.textContent.trim() || !y.textContent.trim()) return null;
  return [JSON.stringify(x.toJSON()), JSON.stringify(y.toJSON())];
}

export const liveWords = (doc: PNode) => {
  let n = 0;
  doc.descendants((b) => {
    if (!b.isTextblock) return true;
    let t = "";
    b.forEach((c) => {
      if (c.isText && !c.marks.some((m) => m.type.name === "del")) t += c.text;
      else if (c.type === N.hard_break) t += " ";
    });
    n += countWords(t);
    return false;
  });
  return n;
};
