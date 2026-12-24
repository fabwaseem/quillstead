// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
/** Every call into Rust, typed by hand to match `src-tauri/src/commands`. */

import { invoke } from "@tauri-apps/api/core";
import { system } from "./system";

export interface AppError {
  code: string;
  message: string;
  hint: string;
}
export type Section = "front" | "body" | "back" | "notes";
export type Kind = "part" | "chapter" | "scene" | "page" | "note" | "folder";
export interface Node {
  id: number;
  parent: number | null;
  section: Section;
  kind: Kind;
  role: string;
  pos: number;
  title: string;
  synopsis: string;
  notes: string;
  status: string;
  label: string;
  pov: number | null;
  storyDate: string;
  target: number;
  include: boolean;
  numbered: boolean;
  trashed: number | null;
  words: number;
  modified: number;
  rev: number;
}
export type CastKind = "character" | "place" | "thread";
export interface Entity {
  id: number;
  kind: CastKind;
  name: string;
  aliases: string[];
  color: string;
  summary: string;
  notes: string;
  fields: [string, string][];
  pos: number;
}
export interface Link {
  entity: number;
  node: number;
  shown: boolean;
}
export interface Mention {
  entity: number;
  node: number;
  count: number;
  near: string;
}
export interface Book {
  title: string;
  subtitle: string;
  author: string;
  series: string;
  seriesNumber: string;
  publisher: string;
  year: string;
  language: string;
  isbnPrint: string;
  isbnEbook: string;
  description: string;
  rights: string;
  contact: string;
  legalName: string;
  sample: boolean;
}
export interface Goals {
  daily: number;
  total: number;
  deadline: string;
  /** Days of the week without a goal, Sunday is 0. */
  rest: number[];
  session: number;
}
export interface Design {
  theme: string;
  trim: string;
  size?: number | null;
  leading?: number | null;
  inside?: number | null;
  outside?: number | null;
  top?: number | null;
  bottom?: number | null;
  opening?: string | null;
  ornament?: string | null;
  number?: string | null;
  rightPage?: boolean | null;
  runningHeads?: boolean | null;
  justify?: boolean | null;
  hyphenate?: boolean | null;
  noFonts?: boolean;
}
export interface Theme {
  id: string;
  name: string;
  note: string;
  body: string;
  display: string;
  size: number;
  leading: number;
  opening: "plain" | "caps" | "drop";
  ornament: string;
  number: "none" | "digit" | "word" | "roman";
  ragged: boolean;
}
export type Ornament = [id: string, w: number, h: number, svg: string];
export interface Shelf {
  themes: Theme[];
  trims: [id: string, w: number, h: number, name: string][];
  ornaments: Ornament[];
}
export interface Patch {
  nodes: Node[];
  removed: number[];
  entities: Entity[];
  entitiesRemoved: number[];
  links: Link[] | null;
  docs: number[];
  undo: string | null;
  redo: string | null;
}
export interface Made {
  id: number;
  patch: Patch;
}
export interface Day {
  day: string;
  added: number;
  removed: number;
  seconds: number;
  sessions: number;
}
export interface Recovery {
  file: string;
  node: number;
  at: number;
  words: number;
  title: string;
}
export interface Opened {
  path: string;
  uid: string;
  book: Book;
  nodes: Node[];
  entities: Entity[];
  links: Link[];
  goals: Goals | null;
  design: Design | null;
  words: string[];
  view: ViewState | null;
  hasCover: boolean;
  today: Day;
  patch: Patch;
  recovery: Recovery[];
}
export interface ViewState {
  view: string;
  here: number | null;
  caret: number;
  shut: number[];
}
export interface Recent {
  path: string;
  uid: string;
  title: string;
  author: string;
  words: number;
  opened: number;
  sample: boolean;
  missing: boolean;
}
export interface Boot {
  settings: Record<string, string>;
  recents: Recent[];
  dataDir: string;
  booksDir: string;
  version: string;
  waiting: string[];
}
export interface Saved {
  rev: number;
  words: number;
  modified: number;
  today: Day;
}
export interface SceneDoc {
  id: number;
  rev: number;
  doc: string;
}
export interface Backup {
  path: string;
  at: number;
  size: number;
  words: number;
  reason: string;
}
export interface Snapshot {
  id: number;
  node: number;
  created: number;
  title: string;
  auto: boolean;
  words: number;
}
export interface DiffPiece {
  k: "same" | "add" | "cut" | "edit";
  bits: { k: "same" | "add" | "cut"; t: string }[];
}
export interface Query {
  text: string;
  matchCase: boolean;
  wholeWord: boolean;
}
export interface Hit {
  node: number;
  nth: number;
  before: string;
  hit: string;
  after: string;
}
export interface Slip {
  at: number;
  len: number;
}
export interface Echo {
  line: number;
  at: number;
  len: number;
  kind: "echo" | "double";
  word: string;
}
export interface Report {
  words: number;
  unique: number;
  habits: { word: string; count: number; per_thousand: number; scenes: [number, number][]; habit: boolean }[];
  phrases: [string, number][];
  adverbs: number;
  sentence: number;
  dialogue: number;
}
export interface Place {
  node: number;
  line: number;
  at: number;
  len: number;
  before: string;
  hit: string;
  after: string;
}
export interface ContinuitySlip {
  key: string;
  kind: "looks" | "age" | "death" | "family" | "body" | "date" | "thread" | "person" | "name" | "spelling";
  who: number | null;
  title: string;
  why: string;
  places: Place[];
  /** Only a pronoun says who is meant. */
  guessed: boolean;
  settled: boolean;
}
export interface Known {
  who: number;
  topic: string;
  value: string;
  guessed: boolean;
  place: Place;
}
export interface Reading {
  slips: ContinuitySlip[];
  known: Known[];
  scenes: number;
  words: number;
}
/** What an editor's Word file would change, scene by scene. */
export interface Returned {
  scenes: { id: number; added: number; cut: number; comments: number }[];
  missing: number[];
  both: number;
  matched: number;
}
export interface Marked {
  id: number;
  changes: boolean;
  comments: boolean;
}
export interface Newcomer {
  name: string;
  aliases: string[];
  kind: "character" | "place";
  count: number;
  scenes: number;
}
export interface Sitting {
  day: string;
  started: number;
  ended: number;
  added: number;
  removed: number;
}
export interface WritingRecord {
  sittings: Sitting[];
  totals: [string, number][];
  today: string;
}
export interface ImportOptions {
  keepBreaks: boolean;
  smarten: boolean;
}
export interface ImportPreview {
  title: string;
  author: string;
  outline: { kind: Kind; title: string; words: number; depth: number }[];
  words: number;
  warnings: string[];
}
export interface Laid {
  key: number;
  pages: number;
  width: number;
  height: number;
  chapters: [number, number][];
  bodyStart: number;
  spine: number;
  ms: number;
}
export type Job =
  | { kind: "epub"; design: Design }
  | { kind: "pdf"; design: Design }
  | { kind: "docx"; options: { courier: boolean; a4: boolean; single: boolean; markup: boolean; titlePage: boolean } }
  | { kind: "submission"; a4: boolean }
  | { kind: "markdown" }
  | { kind: "text" };
export interface Exported {
  path: string;
  bytes: number;
  pages: number | null;
  notes: string[];
}
export interface Voice {
  id: string;
  name: string;
  language: string;
}
export interface Beat {
  ms: number;
  at: number;
  len: number;
}
export type NodeChange = Partial<
  Pick<Node, "title" | "synopsis" | "notes" | "status" | "label" | "storyDate" | "target" | "include" | "numbered"> & { pov: number }
>;

export const isError = (e: unknown): e is AppError => typeof e === "object" && e !== null && "message" in e && "hint" in e;

export const ipc = {
  boot: () => invoke<Boot>("boot"),
  settingSet: (key: string, value: string | null) => invoke<void>("setting_set", { key, value }),
  recents: () => invoke<Recent[]>("recents"),
  forgetRecent: (path: string) => invoke<void>("forget_recent", { path }),
  bookOpen: (path: string) => invoke<Opened>("book_open", { path }),
  bookClose: () => invoke<void>("book_close"),
  bookCreate: (title: string, author: string, path: string | null) => invoke<Opened>("book_create", { title, author, path }),
  bookSample: () => invoke<Opened>("book_sample"),
  metaSet: (key: "book" | "goals" | "design" | "words" | "view", value: unknown) => invoke<void>("meta_set", { key, value }),
  backups: () => invoke<Backup[]>("backups"),
  backupsOf: (uid: string) => invoke<Backup[]>("backups_of", { uid }),
  backupNow: (reason: "manual" | "timer") => invoke<Backup | null>("backup_now", { reason }),
  backupPeek: (uid: string, path: string) => invoke<[string, number][]>("backup_peek", { uid, path }),
  backupRestore: (uid: string, path: string, book: string) => invoke<Opened>("backup_restore", { uid, path, book }),
  recoveryWrite: (uid: string, id: number, doc: string) => invoke<string>("recovery_write", { uid, id, doc }),
  recoveryUse: (file: string, keep: boolean) => invoke<Patch | null>("recovery_use", { file, keep }),
  recoveryClear: (uid: string, id: number) => invoke<void>("recovery_clear", { uid, id }),
  sceneDocs: (ids: number[]) => invoke<SceneDoc[]>("scene_docs", { ids }),
  sceneSave: (id: number, doc: string, rev: number, pasted: number) => invoke<Saved>("scene_save", { id, doc, rev, pasted }),
  nodeAdd: (section: Section, kind: Kind, role: string, parent: number | null, at: number, title: string) =>
    invoke<Made>("node_add", { section, kind, role, parent, at, title }),
  nodeChange: (ids: number[], change: NodeChange) => invoke<Patch>("node_change", { ids, change }),
  nodeMove: (ids: number[], parent: number | null, at: number) => invoke<Patch>("node_move", { ids, parent, at }),
  nodeTrash: (ids: number[]) => invoke<Patch>("node_trash", { ids }),
  nodeRestore: (id: number) => invoke<Patch>("node_restore", { id }),
  nodeDuplicate: (id: number) => invoke<Made>("node_duplicate", { id }),
  trashEmpty: () => invoke<number[]>("trash_empty"),
  sceneSplit: (id: number, first: string, second: string) => invoke<Made>("scene_split", { id, first, second }),
  scenesJoin: (ids: number[]) => invoke<Patch>("scenes_join", { ids }),
  undo: (redo: boolean) => invoke<Patch>("undo", { redo }),
  snapshotTake: (id: number, title: string, doc?: string) => invoke<Snapshot[]>("snapshot_take", { id, title, doc }),
  snapshotAll: (title: string) => invoke<number>("snapshot_all", { title }),
  snapshots: (id: number) => invoke<Snapshot[]>("snapshots", { id }),
  snapshotRestore: (id: number) => invoke<Patch>("snapshot_restore", { id }),
  snapshotDelete: (id: number) => invoke<void>("snapshot_delete", { id }),
  snapshotCompare: (id: number, other: number | null) => invoke<DiffPiece[]>("snapshot_compare", { id, other }),
  findAll: (query: Query) => invoke<Hit[]>("find_all", { query }),
  replaceAll: (query: Query, withText: string, only: [number, number][] | null) =>
    invoke<{ count: number; scenes: number; patch: Patch }>("replace_all", { query, with: withText, only }),
  entitySave: (entity: Entity) => invoke<Made>("entity_save", { entity }),
  entityDelete: (id: number) => invoke<Patch>("entity_delete", { id }),
  linkSet: (entity: number, node: number, shown: boolean | null) => invoke<Patch>("link_set", { entity, node, shown }),
  mentions: () => invoke<Mention[]>("mentions"),
  spellLanguages: () => invoke<string[]>("spell_languages"),
  spellCheck: (lang: string, texts: string[]) => invoke<Slip[][]>("spell_check", { lang, texts }),
  spellSuggest: (lang: string, word: string) => invoke<string[]>("spell_suggest", { lang, word }),
  echoes: (id: number, within: number) => invoke<Echo[]>("echoes", { id, within }),
  habits: () => invoke<Report>("habits"),
  record: () => invoke<WritingRecord>("record"),
  continuity: () => invoke<Reading>("continuity"),
  continuitySettle: (key: string, settle: boolean) => invoke<void>("continuity_settle", { key, settle }),
  returnedRead: (path: string) => invoke<Returned>("returned_read", { path }),
  returnedApply: (path: string) => invoke<Patch>("returned_apply", { path }),
  marked: () => invoke<Marked[]>("marked"),
  namesFind: () => invoke<Newcomer[]>("names_find"),
  castAdd: (people: { name: string; aliases: string[]; kind: CastKind }[]) => invoke<Patch>("cast_add", { people }),
  importRead: (path: string, options: ImportOptions) => invoke<ImportPreview>("import_read", { path, options }),
  importNew: (path: string, options: ImportOptions, title: string, author: string) =>
    invoke<Opened>("import_new", { path, options, title, author }),
  importHere: (path: string, options: ImportOptions) => invoke<Patch>("import_here", { path, options }),
  themes: () => invoke<Shelf>("themes"),
  bookLay: (design: Design) => invoke<Laid>("book_lay", { design }),
  export: (path: string, job: Job, id: number) => invoke<Exported>("export", { path, job, id }),
  stopJob: (id: number) => invoke<void>("stop_job", { id }),
  coverSet: (path: string | null) => invoke<[number, number] | null>("cover_set", { path }),
  voices: () => invoke<Voice[]>("voices"),
  speak: async (voice: string, rate: number, text: string): Promise<{ beats: Beat[]; wav: Blob }> => {
    const b = await invoke<ArrayBuffer>("speak", { voice, rate, text });
    const n = new DataView(b).getUint32(0, true);
    return { beats: JSON.parse(new TextDecoder().decode(new Uint8Array(b, 4, n))), wav: new Blob([b.slice(4 + n)], { type: "audio/wav" }) };
  },
  showInFolder: (path: string) => invoke<void>("show_in_folder", { path }),
  openMade: (path: string) => invoke<void>("open_made", { path }),
  openLink: (which: "maker" | "source" | "licence" | "notices") => invoke<void>("open_link", { which }),
  exportData: (folder: string) => invoke<string>("export_data", { folder }),
};

// WebView2 only takes the pictures from an http address; the other web views use the scheme itself.
const press = system === "windows" ? "http://press.localhost" : "press://localhost";
export const pageUrl = (key: number, page: number, width: number) => `${press}/page/${key}/${page}/${width}`;
export const coverUrl = (stamp: number) => `${press}/cover/${stamp}`;
