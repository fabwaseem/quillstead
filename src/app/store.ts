// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { create } from "zustand";
import {
  type Book,
  type Boot,
  type Day,
  type Design,
  type Entity,
  type Goals,
  ipc,
  isError,
  type Link,
  type Mention,
  type Node,
  type Opened,
  type Patch,
  type Recovery,
} from "@/lib/ipc";

export type View = "write" | "cards" | "outline" | "cast" | "continuity" | "record" | "book";
export type Scope = "scene" | "chapter" | "all";
export type PanelTab = "notes" | "remarks" | "snapshots" | "checks";
export type Dialog =
  | { type: "settings"; tab?: string }
  | { type: "shortcuts" }
  | { type: "backups" }
  | { type: "import"; path?: string; here?: boolean }
  | { type: "returned"; path?: string }
  | { type: "new-book" }
  | { type: "details" }
  | { type: "goals" }
  | { type: "snapshot-all" }
  | { type: "compare"; id: number; other: number | null; title: string }
  | { type: "rescue"; path: string; uid: string; title: string; reason: string }
  | { type: "recovery"; items: Recovery[] }
  | { type: "confirm"; title: string; text: string; action: string; danger?: boolean; run: () => void };

export interface Note {
  id: number;
  tone: "info" | "good" | "bad";
  text: string;
  hint?: string;
  action?: { label: string; run: () => void };
}

export interface Prefs {
  theme: "system" | "light" | "dark";
  font: string;
  size: number;
  lead: number;
  measure: number;
  typewriter: boolean;
  dim: boolean;
  focusPara: boolean;
  smart: boolean;
  quotes: "english" | "french" | "german";
  spell: boolean;
  lang: string;
  mentions: boolean;
  indent: boolean;
  backupMinutes: number;
  backupFolder: string;
  voice: string;
  rate: number;
}
export const DEFAULTS: Prefs = {
  theme: "system",
  font: "Alegreya",
  size: 20,
  lead: 1.6,
  measure: 66,
  typewriter: false,
  dim: true,
  focusPara: false,
  smart: true,
  quotes: "english",
  spell: true,
  lang: "en-GB",
  mentions: false,
  indent: true,
  backupMinutes: 20,
  backupFolder: "",
  voice: "",
  rate: 1,
};

export interface State {
  boot: Boot | null;
  prefs: Prefs;
  /** `turn` is new each time a book is read, so nothing on screen outlives the file it came from. */
  project: { path: string; uid: string; hasCover: boolean; coverStamp: number; turn: number } | null;
  book: Book | null;
  goals: Goals;
  design: Design;
  words: string[];
  nodes: Map<number, Node>;
  cast: Entity[];
  links: Link[];
  mentions: Mention[];
  today: Day;
  undo: string | null;
  redo: string | null;
  view: View;
  scope: Scope;
  /** The scene the caret is in, or was last. */
  here: number | null;
  sel: number[];
  shut: Set<number>;
  panel: PanelTab | null;
  binder: boolean;
  focus: boolean;
  suggest: boolean;
  find: boolean;
  dialog: Dialog | null;
  palette: boolean;
  notes: Note[];
  /** saved, waiting (typed, not yet on the drive) or failed with a reason. */
  save: { state: "saved" | "waiting" | "failed"; why?: string; hint?: string };
  busy: string | null;
  /** The character, place or thread shown in the Cast view. */
  castOpen: number | null;
  /** Moves when snapshots of the current scene change. */
  snapStamp: number;
  /** The last layout of the finished book, for page counts and the spine. */
  laid: { key: number; pages: number; spine: number } | null;
  /** A session goal starts from the words already written today. */
  sprint: { until: number; from: number; minutes: number } | null;
}

export const NO_GOALS: Goals = { daily: 0, total: 0, deadline: "", rest: [], session: 0 };
const noDay: Day = { day: "", added: 0, removed: 0, seconds: 0, sessions: 0 };

const closed = {
  project: null,
  book: null,
  goals: NO_GOALS,
  design: { theme: "hearth", trim: "5.5x8.5" },
  words: [],
  nodes: new Map<number, Node>(),
  cast: [],
  links: [],
  mentions: [],
  today: noDay,
  undo: null,
  redo: null,
  view: "write" as View,
  here: null,
  sel: [],
  shut: new Set<number>(),
  find: false,
  save: { state: "saved" as const },
  sprint: null,
  snapStamp: 0,
  castOpen: null,
  laid: null,
};

export const useApp = create<State>(() => ({
  boot: null,
  prefs: DEFAULTS,
  scope: "all",
  panel: "notes",
  binder: true,
  focus: false,
  suggest: false,
  dialog: null,
  palette: false,
  notes: [],
  busy: null,
  ...closed,
}));

export const set = useApp.setState;
export const get = useApp.getState;
export const openDialog = (dialog: Dialog | null) => set({ dialog });

let noteId = 0;
export function say(n: Omit<Note, "id">) {
  const id = ++noteId;
  // Errors stay until they are read. Of the rest only the latest is worth space.
  set((s) => ({ notes: [...s.notes.filter((x) => x.tone === "bad" && x.text !== n.text).slice(-2), { ...n, id }] }));
  if (n.tone !== "bad") setTimeout(() => dismiss(id), n.action ? 9000 : 5000);
  return id;
}
export const dismiss = (id: number) => set((s) => ({ notes: s.notes.filter((n) => n.id !== id) }));

/** Run something and turn a failure into a plain message. */
export async function attempt<T>(p: Promise<T>): Promise<T | undefined> {
  try {
    return await p;
  } catch (e) {
    fail(e);
    return undefined;
  }
}
export function fail(e: unknown) {
  if (isError(e)) {
    if (e.code === "cancelled") return;
    say({
      tone: "bad",
      text: e.message,
      hint: e.hint,
    });
  } else {
    console.error(e);
    say({
      tone: "bad",
      text: "Something went wrong in the window.",
      hint: "Your text is saved. If this keeps happening, restart Quillstead.",
    });
  }
}

export function setPref<K extends keyof Prefs>(key: K, value: Prefs[K]) {
  set((s) => ({ prefs: { ...s.prefs, [key]: value } }));
  void attempt(ipc.settingSet(`pref.${key}`, JSON.stringify(value)));
  // Rust reads this one itself when it makes a backup.
  if (key === "backupFolder") void attempt(ipc.settingSet("backupFolder", String(value)));
}
export function readPrefs(settings: Record<string, string>): Prefs {
  const p = { ...DEFAULTS } as Record<string, unknown>;
  for (const k of Object.keys(DEFAULTS)) {
    const v = settings[`pref.${k}`];
    if (v === undefined) continue;
    try {
      const x = JSON.parse(v);
      if (typeof x === typeof p[k]) p[k] = x;
    } catch {
      // An unreadable preference falls back to its default.
    }
  }
  return p as unknown as Prefs;
}

let turn = 0;
/** Books made before a setting existed lack it. */
export function install(o: Opened) {
  const nodes = new Map(o.nodes.map((n) => [n.id, n]));
  const v = o.view;
  const here = v?.here && nodes.get(v.here)?.trashed === null ? v.here : null;
  set((s) => ({
    ...closed,
    project: { path: o.path, uid: o.uid, hasCover: o.hasCover, coverStamp: Date.now(), turn: ++turn },
    book: o.book,
    goals: { ...NO_GOALS, ...o.goals },
    design: { theme: "hearth", trim: "5.5x8.5", ...o.design },
    words: o.words,
    nodes,
    cast: o.entities,
    links: o.links,
    today: o.today,
    undo: o.patch.undo,
    redo: o.patch.redo,
    view: (["write", "cards", "outline", "cast", "continuity", "record", "book"] as View[]).find((x) => x === v?.view) ?? "write",
    here,
    sel: here ? [here] : [],
    shut: new Set(v?.shut ?? []),
    dialog: o.recovery.length ? { type: "recovery", items: o.recovery } : null,
    scope: s.scope,
  }));
}
export const uninstall = () => set({ ...closed, nodes: new Map(), shut: new Set(), focus: false });

/** Take over what a change in Rust did. */
export function apply(p: Patch) {
  set((s) => {
    const nodes = p.nodes.length || p.removed.length ? new Map(s.nodes) : s.nodes;
    for (const n of p.nodes) nodes.set(n.id, n);
    for (const id of p.removed) nodes.delete(id);
    let cast = s.cast;
    if (p.entities.length || p.entitiesRemoved.length) {
      const m = new Map(cast.map((e) => [e.id, e]));
      for (const e of p.entities) m.set(e.id, e);
      for (const id of p.entitiesRemoved) m.delete(id);
      cast = [...m.values()].sort((a, b) => a.kind.localeCompare(b.kind) || a.pos - b.pos || a.id - b.id);
    }
    return {
      nodes,
      cast,
      links: p.links ?? s.links,
      undo: p.undo,
      redo: p.redo,
      sel: s.sel.filter((i) => nodes.has(i)),
      here: s.here !== null && nodes.has(s.here) ? s.here : null,
    };
  });
}
