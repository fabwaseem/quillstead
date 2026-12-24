// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { getCurrentWindow } from "@tauri-apps/api/window";
import { open as pick, save as pickSave } from "@tauri-apps/plugin-dialog";
import { TextSelection } from "prosemirror-state";
import type { EditorView } from "prosemirror-view";
import { dropSheets, halves, openSheet, reload, saveAll, sheet } from "@/features/editor/desk";
import { ipc, isError, type Kind, type Node, type NodeChange, type Opened, type Patch, type Section } from "@/lib/ipc";
import { system } from "@/lib/system";
import { holdsText, nameOf, treeOf } from "@/lib/tree";
import { apply, attempt, fail, get, install, openDialog, say, set, uninstall, type View } from "./store";

// Tests answer the file pickers themselves, since nothing in the page can click them.
const canned = () => (window as unknown as { __answers?: unknown[] }).__answers?.shift();
type Filter = { name: string; extensions: string[] };
export async function pickFile(title: string, filters: Filter[]): Promise<string | null> {
  const a = canned();
  return (a !== undefined ? a : await pick({ title, filters, multiple: false })) as string | null;
}
export async function pickFolder(title: string): Promise<string | null> {
  const a = canned();
  return (a !== undefined ? a : await pick({ title, directory: true })) as string | null;
}
export async function pickTarget(title: string, name: string, filters: Filter[]): Promise<string | null> {
  const a = canned();
  return (a !== undefined ? a : await pickSave({ title, defaultPath: name, filters })) as string | null;
}

/** Wait for a save, then run a change to the structure, then take over what changed. */
async function change(p: () => Promise<Patch>): Promise<Patch | undefined> {
  if (!(await saveAll())) {
    say({ tone: "bad", text: "Your latest words are not saved yet, so this had to wait.", hint: get().save.hint });
    return undefined;
  }
  const r = await attempt(p());
  if (r) {
    apply(r);
    await attempt(reload(r.docs));
    if (r.docs.length || r.entities.length || r.entitiesRemoved.length) refreshMentions();
  }
  return r;
}

// Books

let mentionTimer = 0;
export function refreshMentions(wait = 50) {
  clearTimeout(mentionTimer);
  mentionTimer = window.setTimeout(async () => {
    if (!get().project) return;
    try {
      const mentions = await ipc.mentions();
      if (get().project) set({ mentions });
    } catch {
      // The next change asks again.
    }
  }, wait);
}

async function enter(open: () => Promise<Opened>, what: string): Promise<boolean> {
  set({ busy: what });
  try {
    if (get().project && !(await leave())) return false;
    const o = await open();
    dropSheets();
    install(o);
    refreshMentions();
    void refreshRecents();
    pickScene();
    if (get().here !== null && get().view === "write") goTo(get().here!, o.view?.caret ?? "start");
    return true;
  } catch (e) {
    fail(e);
    return false;
  } finally {
    set({ busy: null });
  }
}

/** Save everything before a book goes away. False keeps it open. */
async function leave(): Promise<boolean> {
  rememberView();
  if (await saveAll()) return true;
  const s = get().save;
  openDialog({
    type: "confirm",
    title: "Some words are not in the book file",
    text: `${s.why ?? ""} ${s.hint ?? ""} You can stay and let Quillstead keep trying, or leave with the copy it kept.`,
    action: "Leave anyway",
    danger: true,
    run: () => {
      dropSheets();
      void ipc.bookClose().then(uninstall, uninstall);
    },
  });
  return false;
}

export async function openBook(path: string, uid = "", title = "") {
  // Opening checks the whole file, so show at once that the click was heard.
  if (get().project && !(await leave())) return;
  set({ busy: "Opening the book" });
  try {
    const o = await ipc.bookOpen(path);
    dropSheets();
    install(o);
    refreshMentions();
    // Back on the line where writing stopped.
    if (get().here !== null && get().view === "write") goTo(get().here!, o.view?.caret ?? null);
  } catch (e) {
    if (isError(e) && uid && ["corrupt", "not_found", "not_book", "database"].includes(e.code))
      openDialog({ type: "rescue", path, uid, title, reason: e.message });
    else fail(e);
  } finally {
    set({ busy: null });
  }
  pickScene();
}
function pickScene() {
  if (!get().project || get().here !== null) return;
  const first = treeOf(get().nodes).scenes[0];
  if (first) set({ here: first.id, sel: [first.id] });
}
export async function chooseBook() {
  const p = await pickFile("Open a book", [{ name: "Quillstead book", extensions: ["quillstead"] }]);
  if (p) await openBook(p);
}
export const openSample = () => enter(() => ipc.bookSample(), "Laying out the sample");
export const createBook = (title: string, author: string, path: string | null) =>
  enter(() => ipc.bookCreate(title, author, path), "Making the book");
export const enterWith = enter;

export async function closeBook() {
  if (!(await leave())) return;
  await attempt(ipc.bookClose());
  dropSheets();
  uninstall();
  await refreshRecents();
}

/** The shelf and the "Open again" menu show what is true now, not at the start. */
async function refreshRecents() {
  const recents = await attempt(ipc.recents());
  const boot = get().boot;
  if (recents && boot) set({ boot: { ...boot, recents } });
}

let viewTimer = 0;
export function rememberView(soon = false) {
  clearTimeout(viewTimer);
  const go = () => {
    const s = get();
    if (!s.project) return;
    const caret = s.here === null ? 0 : (sheet(s.here)?.state.selection.head ?? 0);
    void ipc.metaSet("view", { view: s.view, here: s.here, caret, shut: [...s.shut] }).catch(() => {});
  };
  if (soon) viewTimer = window.setTimeout(go, 1500);
  else go();
}
export function show(view: View) {
  set({ view, focus: view === "write" ? get().focus : false });
  rememberView(true);
}

// Where the caret is

let seek: { id: number; at: number | "start" | "end" | null; then?: (v: EditorView) => void } | null = null;
const seekers = new Set<() => void>();
export const onSeek = (f: () => void) => {
  seekers.add(f);
  return () => void seekers.delete(f);
};
export const takeSeek = (id: number) => {
  if (seek?.id !== id) return null;
  const s = seek;
  seek = null;
  return s;
};
export const seeking = () => seek?.id ?? null;

/** Bring a scene into view, with the caret in it if asked. */
export function goTo(id: number, at: number | "start" | "end" | null = null, then?: (v: EditorView) => void) {
  const n = get().nodes.get(id);
  if (!n) return;
  const t = treeOf(get().nodes);
  const leaf = holdsText(n) ? n : t.under(id).find(holdsText);
  set({ sel: [id], ...(leaf ? { here: leaf.id } : {}), view: get().view === "write" || at !== null || then ? "write" : get().view });
  if (leaf && get().view === "write") {
    seek = { id: leaf.id, at, then };
    for (const f of seekers) f();
  }
  rememberView(true);
}

export function step(dir: 1 | -1) {
  const t = treeOf(get().nodes);
  const i = t.leaves.findIndex((n) => n.id === get().here);
  const n = t.leaves[i + dir];
  if (n) goTo(n.id, "start");
}

// Structure

export async function addNode(
  kind: Kind,
  opts: { after?: number; into?: number | null; section?: Section; role?: string; title?: string } = {},
) {
  const s = get();
  const t = treeOf(s.nodes);
  const near = s.nodes.get(opts.after ?? s.sel.at(-1) ?? s.here ?? -1);
  const section: Section = opts.section ?? (kind === "note" || kind === "folder" ? "notes" : kind === "page" ? "back" : "body");
  let parent: number | null = opts.into ?? null;
  let at = Number.MAX_SAFE_INTEGER;
  if (opts.into === undefined && near && near.section === section) {
    // The new thing goes right after the nearest ancestor of its own kind.
    let x: Node | undefined = near;
    const chain: Node[] = [];
    while (x) {
      chain.push(x);
      x = x.parent === null ? undefined : s.nodes.get(x.parent);
    }
    const peer = chain.find((c) => c.kind === kind || (section === "notes" && c.kind !== "folder"));
    const host = chain.find((c) =>
      kind === "scene" ? c.kind === "chapter" : kind === "chapter" ? c.kind === "part" : c.kind === "folder",
    );
    if (peer) {
      parent = peer.parent;
      at = t.kids(parent, section).findIndex((k) => k.id === peer.id) + 1;
    } else if (host) {
      parent = host.id;
      at = kind === "chapter" ? 0 : at;
    } else if (kind === "part") {
      const top = chain.at(-1);
      at = t.kids(null, section).findIndex((k) => k.id === top?.id) + 1;
    }
  }
  if (kind === "scene" && parent === null) {
    const last = t.scenes.at(-1)?.parent ?? [...s.nodes.values()].find((n) => n.kind === "chapter" && n.trashed === null)?.id;
    if (last === undefined || last === null) return addNode("chapter");
    parent = last;
  }
  let id = 0;
  const done = await change(async () => {
    const m = await ipc.nodeAdd(section, kind, opts.role ?? "", parent, at, opts.title ?? "");
    id = m.id;
    return m.patch;
  });
  if (!done) return undefined;
  if (get().view === "write") goTo(id, "start");
  else set({ sel: [id] });
  return id;
}
export const changeNode = (ids: number[], c: NodeChange) => change(() => ipc.nodeChange(ids, c));
export const moveNodes = (ids: number[], parent: number | null, at: number) => change(() => ipc.nodeMove(ids, parent, at));
export async function trashNodes(ids: number[]) {
  const s = get();
  const t = treeOf(s.nodes);
  const names = ids.map((i) => s.nodes.get(i)).filter((n): n is Node => !!n);
  if (!names.length) return;
  const gone = new Set(ids.flatMap((i) => t.under(i).map((n) => n.id)));
  const i = t.leaves.findIndex((n) => gone.has(n.id));
  // The neighbour before, else the one after, but not the title page while there is a story.
  const stay = t.leaves.filter((n) => !gone.has(n.id));
  const near = stay.filter((n) => n.section === names[0]!.section);
  const next = near.findLast((n) => t.leaves.indexOf(n) < i) ?? near[0] ?? stay[0];
  if (!(await change(() => ipc.nodeTrash(ids)))) return;
  if (s.here !== null && gone.has(s.here)) set({ here: next?.id ?? null });
  set({ sel: next ? [next.id] : [] });
  say({
    tone: "info",
    text: names.length === 1 ? `“${nameOf(names[0]!, t)}” is in the Trash.` : `${names.length} items are in the Trash.`,
    action: { label: "Undo", run: () => void undoStep(false) },
  });
}
export const restoreNode = (id: number) => change(() => ipc.nodeRestore(id));
export function emptyTrash() {
  const n = treeOf(get().nodes).trash.length;
  openDialog({
    type: "confirm",
    title: "Delete the Trash for good?",
    text: `${n === 1 ? "One item" : `${n} items`} and their snapshots will be deleted. This cannot be undone, but a backup of the whole book is made first.`,
    action: "Delete for good",
    danger: true,
    run: async () => {
      await saveAll();
      const gone = await attempt(ipc.trashEmpty());
      if (!gone) return;
      const nodes = new Map(get().nodes);
      for (const id of gone) nodes.delete(id);
      dropSheets(gone);
      set({ nodes, undo: null, redo: null });
    },
  });
}
export async function duplicateNode(id: number) {
  await change(async () => {
    const m = await ipc.nodeDuplicate(id);
    set({ sel: [m.id] });
    return m.patch;
  });
}
export async function splitHere() {
  const id = get().here;
  const s = id === null ? undefined : sheet(id);
  const n = id === null ? undefined : get().nodes.get(id);
  if (!s || !n || id === null) return;
  if (n.kind !== "scene" && n.kind !== "note") return say({ tone: "info", text: "Only scenes and notes can be split." });
  const h = halves(s);
  if (!h) return say({ tone: "info", text: "Put the caret between two pieces of text to split the scene there." });
  let made = 0;
  await change(async () => {
    const m = await ipc.sceneSplit(id, h[0], h[1]);
    made = m.id;
    return m.patch;
  });
  if (made) goTo(made, "start");
}
export async function joinScenes(ids: number[]) {
  const t = treeOf(get().nodes);
  const order = t.leaves.filter((n) => ids.includes(n.id)).map((n) => n.id);
  if (await change(() => ipc.scenesJoin(order))) set({ sel: [order[0]!], here: order[0]! });
}
/** Join the scene with the caret to the one before it. */
export function joinBefore() {
  const t = treeOf(get().nodes);
  const i = t.scenes.findIndex((n) => n.id === get().here);
  if (i > 0) void joinScenes([t.scenes[i - 1]!.id, t.scenes[i]!.id]);
  else say({ tone: "info", text: "There is no scene before this one." });
}
export async function undoStep(redo: boolean) {
  const label = redo ? get().redo : get().undo;
  if (!label) return say({ tone: "info", text: redo ? "Nothing to redo in the binder." : "Nothing to undo in the binder." });
  const p = await change(() => ipc.undo(redo));
  if (p) say({ tone: "info", text: `${redo ? "Done again" : "Undone"}: ${label.toLowerCase()}.` });
}

export async function takeSnapshot(title = "") {
  const id = get().here;
  if (id === null) return;
  // The text as it stands at this moment. Waiting for the save would let later typing into it.
  const now = sheet(id)?.state.doc;
  const list = await attempt(ipc.snapshotTake(id, title, now && JSON.stringify(now.toJSON())));
  if (!list) return;
  set({ snapStamp: Date.now() });
  say({
    tone: "good",
    text: "Snapshot kept. Compare or restore it from the side panel.",
    action: { label: "Show", run: () => set({ panel: "snapshots", focus: false }) },
  });
}

/** Every system prints PDF files best, so the manuscript becomes one and opens ready to print. */
export async function printManuscript() {
  if (!(await saveAll())) return;
  set({ busy: "Laying out the manuscript to print" });
  const dir = get().boot?.dataDir ?? "";
  const a4 = !/^en-(US|CA)$/.test(get().book?.language ?? "");
  const r = await attempt(
    ipc.export(`${dir}${system === "windows" ? "\\" : "/"}Manuscript to print.pdf`, { kind: "submission", a4 }, Date.now() % 1_000_000),
  );
  set({ busy: null });
  if (r) await attempt(ipc.openMade(r.path));
}

export { change, reload, saveAll };

// Showing a place in the text

/** Position in the document of a UTF-16 offset in one line of the scene's plain text. */
export function linePos(view: EditorView, line: number, at: number): number | null {
  let n = 0;
  let found: number | null = null;
  view.state.doc.descendants((b, pos) => {
    if (found !== null) return false;
    if (b.type.name === "scene_break") {
      n++;
      return false;
    }
    if (!b.isTextblock) return true;
    let off = 0;
    b.forEach((c, o) => {
      if (found !== null) return;
      if (c.isText && !c.marks.some((m) => m.type.name === "del")) {
        const len = c.text!.length;
        if (n === line && at <= off + len) found = pos + 1 + o + (at - off);
        off += len;
      } else if (c.type.name === "hard_break") {
        if (n === line && at <= off) found = pos + 1 + o;
        n++;
        off = 0;
      }
    });
    if (found === null && n === line && at <= off) found = pos + 1 + b.content.size;
    n++;
    return false;
  });
  return found;
}
export function select(view: EditorView, from: number, to: number) {
  const size = view.state.doc.content.size;
  view.dispatch(
    view.state.tr.setSelection(TextSelection.create(view.state.doc, Math.min(from, size), Math.min(to, size))).scrollIntoView(),
  );
  view.focus();
}
export const prepare = openSheet;

/** The window is going: save, then let it go. Rust makes the closing backup. */
export async function quit(): Promise<void> {
  if (get().project && !(await leave())) return;
  await getCurrentWindow().destroy();
}
