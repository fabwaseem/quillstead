// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { ArrowRight, Check, ClockCounterClockwise, Trash, X } from "@phosphor-icons/react";
import clsx from "clsx";
import type { Node as PNode } from "prosemirror-model";
import { type ReactNode, useEffect, useMemo, useRef, useState } from "react";
import { change, changeNode, goTo, linePos, saveAll, select, takeSnapshot } from "@/app/actions";
import { keysOf, run } from "@/app/commands";
import { apply, attempt, fail, get, openDialog, type PanelTab, say, set, setPref, useApp } from "@/app/store";
import {
  Button,
  colorVar,
  DraftArea,
  DraftField,
  Empty,
  IconButton,
  Labeled,
  NumberField,
  Toggle,
  useDraft,
} from "@/components/ui/controls";
import { Menu } from "@/components/ui/overlays";
import { LabelChoice, PovChoice, StatusChoice } from "@/features/cards/shared";
import { useAppearances } from "@/features/cast/Cast";
import { sheet } from "@/features/editor/desk";
import { useNow } from "@/features/editor/now";
import { paint } from "@/features/editor/paint";
import { M, N } from "@/features/editor/schema";
import { type Change, changesIn, settle } from "@/features/editor/suggest";
import { learn } from "@/features/editor/TextMenu";
import { type Echo, ipc, type Marked, type Node, type Report, type Snapshot } from "@/lib/ipc";
import { hasSpelling, systemName } from "@/lib/system";
import { nameOf, treeOf } from "@/lib/tree";
import { num, plural, when } from "@/lib/words";

const TABS: [PanelTab, string][] = [
  ["notes", "Notes"],
  ["remarks", "Comments"],
  ["snapshots", "Snapshots"],
  ["checks", "Checks"],
];

export function Inspector({ tab }: { tab: PanelTab }) {
  const here = useApp((s) => s.here);
  const sel = useApp((s) => s.sel.at(-1));
  const nodes = useApp((s) => s.nodes);
  const id = tab === "notes" ? (sel ?? here) : here;
  const n = id === null || id === undefined ? undefined : nodes.get(id);
  return (
    <aside aria-label="Side panel" className="tools flex h-full flex-col border-l border-line">
      <div role="tablist" aria-label="Side panel" className="flex h-[42px] shrink-0 items-stretch border-b border-line px-1.5">
        {TABS.map(([t, l], i) => (
          <button
            key={t}
            type="button"
            role="tab"
            aria-selected={t === tab}
            tabIndex={t === tab ? 0 : -1}
            onClick={() => set({ panel: t })}
            onKeyDown={(e) => {
              const d = e.key === "ArrowRight" ? 1 : e.key === "ArrowLeft" ? -1 : 0;
              if (!d) return;
              const j = (i + d + TABS.length) % TABS.length;
              set({ panel: TABS[j]![0] });
              (e.currentTarget.parentElement?.children[j] as HTMLElement | undefined)?.focus();
            }}
            className={clsx(
              "relative shrink-0 grow px-1 focus-visible:-outline-offset-2",
              t === tab ? "font-medium" : "text-ink-2 hover:text-ink",
            )}
          >
            {l}
            {t === tab && <span className="absolute inset-x-2 -bottom-px h-0.5 bg-flame" />}
          </button>
        ))}
      </div>
      <div className="min-h-0 flex-1 overflow-y-auto px-4 py-3.5" role="tabpanel">
        {!n ? (
          <Empty title="Nothing chosen">Pick a scene in the binder to see its notes here.</Empty>
        ) : tab === "notes" ? (
          <Notes key={n.id} n={n} />
        ) : tab === "remarks" ? (
          <Remarks key={n.id} n={n} />
        ) : tab === "snapshots" ? (
          <Snapshots key={n.id} n={n} />
        ) : (
          <Checks key={n.id} n={n} />
        )}
      </div>
    </aside>
  );
}

const Head = ({ children, aside }: { children: ReactNode; aside?: ReactNode }) => (
  <div className="flex min-h-7 items-center gap-2">
    <h3 className="min-w-0 flex-1 truncate font-serif text-lg font-medium">{children}</h3>
    {aside}
  </div>
);

function Notes({ n }: { n: Node }) {
  const t = treeOf(useApp((s) => s.nodes));
  const save = (c: Parameters<typeof changeNode>[1]) => void changeNode([n.id], c);
  const scene = n.kind === "scene";
  return (
    <div className="flex flex-col gap-3.5">
      <Head>{nameOf(n, t)}</Head>
      <DraftField label="Title" value={n.title} placeholder={nameOf(n, t)} onSave={(title) => save({ title })} />
      {n.section === "body" && <DraftArea label="What happens" rows={4} value={n.synopsis} onSave={(synopsis) => save({ synopsis })} />}
      {scene && (
        <>
          <div className="grid grid-cols-2 gap-3">
            <PovChoice node={n} />
            <DraftField label="Story date" placeholder="1905-05-02" value={n.storyDate} onSave={(storyDate) => save({ storyDate })} />
            <StatusChoice node={n} />
            <LabelChoice node={n} />
          </div>
          <Appears n={n} />
        </>
      )}
      {n.section === "body" && (
        <NumberField
          label="Target length"
          empty="No target"
          unit="words"
          step={100}
          min={0}
          max={1_000_000}
          value={n.target || null}
          onValue={(v) => save({ target: v ?? 0 })}
        />
      )}
      {n.section === "body" && n.target > 0 && (
        <Bar part={t.words(n.id) / n.target} label={`${num(t.words(n.id))} of ${num(n.target)} words`} />
      )}
      {n.section !== "notes" && (
        <DraftArea label="Private notes" hint="Never part of the book." rows={6} value={n.notes} onSave={(notes) => save({ notes })} />
      )}
      {n.section !== "notes" && <Toggle label="Include in the finished book" value={n.include} onValue={(include) => save({ include })} />}
    </div>
  );
}
export const Bar = ({ part, label }: { part: number; label: string }) => (
  <div>
    <div
      className="h-1.5 overflow-hidden rounded-sm bg-press"
      role="progressbar"
      aria-valuenow={Math.round(Math.min(1, part) * 100)}
      aria-label={label}
    >
      <div className="h-full bg-flame transition-[width] duration-200" style={{ width: `${Math.min(100, part * 100)}%` }} />
    </div>
    <p className="num mt-1 text-sm text-ink-2">{label}</p>
  </div>
);

function Appears({ n }: { n: Node }) {
  const cast = useApp((s) => s.cast);
  const seen = useAppearances();
  const here = cast.filter((e) => seen.has(`${e.id}:${n.id}`));
  const rest = cast.filter((e) => !seen.has(`${e.id}:${n.id}`));
  const link = (e: number, shown: boolean | null) => void attempt(ipc.linkSet(e, n.id, shown)).then((p) => p && apply(p));
  return (
    <div>
      <span className="text-sm text-ink-2">In this scene</span>
      <div className="mt-1 flex flex-wrap gap-1">
        {here.map((e) => (
          <span key={e.id} className="group flex h-[26px] items-center rounded border border-line bg-page pl-2">
            <span className="mr-1.5 size-2 rounded-full" style={{ background: colorVar(e.color) }} />
            <button type="button" onClick={() => set({ view: "cast", castOpen: e.id })} className="max-w-36 truncate hover:underline">
              {e.name}
            </button>
            <button
              type="button"
              aria-label={`${e.name} is not in this scene`}
              title="Not in this scene"
              onClick={() => link(e.id, seen.get(`${e.id}:${n.id}`)?.by === "hand" ? null : false)}
              className="grid size-6 place-items-center text-ink-2 hover:text-ink"
            >
              <X size={11} />
            </button>
          </span>
        ))}
        {rest.length > 0 && (
          <Menu items={() => rest.map((e) => ({ label: e.name, run: () => link(e.id, true) }))}>
            <button type="button" className="h-[26px] rounded px-2 text-ink-2 hover:bg-hover hover:text-ink">
              Add
            </button>
          </Menu>
        )}
        {!cast.length && <span className="text-ink-2">Add characters and places in Cast, and they show up here by themselves.</span>}
      </div>
    </div>
  );
}

// Comments, footnotes and suggested changes

interface Found {
  remarks: { id: string; text: string; at: number; done: boolean; from: number; to: number; quote: string }[];
  notes: { pos: number; text: string }[];
  changes: Change[];
}
function gather(doc: PNode): Found {
  const remarks = new Map<string, Found["remarks"][number]>();
  const notes: Found["notes"] = [];
  doc.descendants((x, pos) => {
    if (x.type === N.footnote) notes.push({ pos, text: x.attrs.text });
    for (const m of x.marks) {
      if (m.type !== M.comment) continue;
      const r = remarks.get(m.attrs.id);
      if (r) {
        r.to = pos + x.nodeSize;
        r.quote += x.text ?? "";
      } else
        remarks.set(m.attrs.id, {
          ...(m.attrs as { id: string; text: string; at: number; done: boolean }),
          from: pos,
          to: pos + x.nodeSize,
          quote: x.text ?? "",
        });
    }
  });
  return { remarks: [...remarks.values()], notes, changes: changesIn(doc) };
}

/** The way from one marked scene to the next, for working through an editor's changes. */
function Elsewhere({ n, quiet }: { n: Node; quiet: boolean }) {
  const [list, setList] = useState<Marked[]>([]);
  const nodes = useApp((s) => s.nodes);
  const saved = useApp((s) => s.save.state);
  // biome-ignore lint/correctness/useExhaustiveDependencies: another scene or a new save is the reason to look again
  useEffect(() => {
    if (saved !== "saved") return;
    let old = false;
    ipc.marked().then(
      (l) => !old && setList(l),
      () => {},
    );
    return () => {
      old = true;
    };
  }, [saved, n.id, nodes]);
  const others = list.filter((m) => m.id !== n.id);
  if (!others.length) return quiet ? null : <p className="text-ink-2">No other scene has comments or changes waiting.</p>;
  const order = treeOf(nodes).scenes.map((s) => s.id);
  const at = order.indexOf(n.id);
  const next = others.find((m) => order.indexOf(m.id) > at) ?? others[0]!;
  return (
    <div className="flex items-center gap-2 border-y border-line py-1.5">
      <span className="num min-w-0 flex-1 text-ink-2">{plural(others.length, "other scene")} with comments or changes</span>
      <Button icon={ArrowRight} onClick={() => goTo(next.id, "start")}>
        Next
      </Button>
    </div>
  );
}

function Remarks({ n }: { n: Node }) {
  const { view, id, aside } = useNow();
  useNow((s) => s.rest);
  const v = id === n.id && view && !view.isDestroyed ? view : (sheet(n.id)?.view ?? null);
  const doc = v?.state.doc ?? sheet(n.id)?.state.doc;
  const f = useMemo(() => (doc ? gather(doc) : null), [doc]);
  const suggest = useApp((s) => s.suggest);
  if (!v || !f)
    return (
      <Empty title="Comments and footnotes" action={<Button onClick={() => goTo(n.id, "start")}>Open the scene</Button>}>
        Open the scene in Write to read and answer its comments.
      </Empty>
    );
  const setRemark = (r: Found["remarks"][number], c: Partial<Found["remarks"][number]> | null) => {
    const cur = gather(v.state.doc).remarks.find((x) => x.id === r.id);
    if (!cur) return;
    const tr = v.state.tr;
    v.state.doc.nodesBetween(cur.from, cur.to, (x, pos) => {
      const m = x.marks.find((m) => m.type === M.comment && m.attrs.id === r.id);
      if (!m) return;
      tr.removeMark(pos, pos + x.nodeSize, m);
      if (c) tr.addMark(pos, pos + x.nodeSize, M.comment!.create({ ...m.attrs, ...c }));
    });
    v.dispatch(tr.setMeta("direct", true));
  };
  const setNote = (i: number, text: string | null) => {
    const cur = gather(v.state.doc).notes[i];
    if (!cur) return;
    v.dispatch(
      (text === null ? v.state.tr.delete(cur.pos, cur.pos + 1) : v.state.tr.setNodeMarkup(cur.pos, null, { text })).setMeta("direct", true),
    );
  };
  const decide = (list: Change[], ok: boolean) => v.dispatch(settle(v.state.tr, list, ok));
  const none = !f.remarks.length && !f.notes.length && !f.changes.length;
  return (
    <div className="flex flex-col gap-5">
      <div className="flex flex-wrap gap-2">
        <Button onMouseDown={(e) => e.preventDefault()} onClick={() => run("remark")}>
          Comment
        </Button>
        <Button onMouseDown={(e) => e.preventDefault()} onClick={() => run("footnote")}>
          Footnote
        </Button>
      </div>
      <Elsewhere n={n} quiet={none} />
      {none && (
        <p className="text-ink-2">
          No comments, footnotes or suggested changes in this scene. Select a few words and press {keysOf("remark")} to leave yourself a
          note.
        </p>
      )}
      {f.remarks.length > 0 && (
        <section className="flex flex-col gap-2">
          <Head>Comments</Head>
          {f.remarks.map((r) => (
            <div key={r.id} className={clsx("border-l-[3px] pl-2.5", r.done ? "border-line" : "border-flame")}>
              <button
                type="button"
                onClick={() => select(v, r.from, r.to)}
                className={clsx(
                  "block w-full truncate rounded text-left font-serif italic hover:bg-hover",
                  r.done && "text-ink-2 line-through",
                )}
              >
                {r.quote}
              </button>
              <Area
                label="Comment"
                value={r.text}
                on={aside?.kind === "remark" && aside.id === r.id}
                placeholder="What should happen here?"
                onSave={(text) => setRemark(r, { text })}
              />
              <div className="flex items-center text-sm text-ink-2">
                <span className="num min-w-0 flex-1 truncate">{r.at ? when(r.at) : ""}</span>
                <IconButton
                  icon={Check}
                  size={26}
                  label={r.done ? "Open again" : "Done"}
                  on={r.done}
                  onClick={() => setRemark(r, { done: !r.done })}
                />
                <IconButton icon={Trash} size={26} label="Remove the comment" onClick={() => setRemark(r, null)} />
              </div>
            </div>
          ))}
        </section>
      )}
      {f.notes.length > 0 && (
        <section className="flex flex-col gap-2">
          <Head>Footnotes</Head>
          {f.notes.map((x, i) => (
            <div key={i} className="flex gap-2">
              <button
                type="button"
                aria-label={`Go to footnote ${i + 1}`}
                onClick={() => select(v, x.pos, x.pos + 1)}
                className="num mt-1 size-6 shrink-0 rounded text-candle hover:bg-hover"
              >
                {i + 1}
              </button>
              <div className="min-w-0 flex-1">
                <Area
                  label={`Footnote ${i + 1}`}
                  value={x.text}
                  on={aside?.kind === "note" && aside.pos === x.pos}
                  placeholder="The note itself. *Stars* make italics."
                  onSave={(t) => setNote(i, t)}
                />
              </div>
              <IconButton icon={Trash} size={26} label="Remove the footnote" onClick={() => setNote(i, null)} />
            </div>
          ))}
        </section>
      )}
      {(f.changes.length > 0 || suggest) && (
        <section className="flex flex-col gap-1.5">
          <Head>Suggested changes</Head>
          {!f.changes.length && (
            <p className="text-ink-2">Revision marks are on. What you add and take out is listed here until you decide.</p>
          )}
          {f.changes.length > 0 && (
            <div className="mb-1 flex gap-2">
              <Button onClick={() => decide(changesIn(v.state.doc), true)}>Accept all</Button>
              <Button onClick={() => decide(changesIn(v.state.doc), false)}>Decline all</Button>
            </div>
          )}
          {f.changes.slice(0, 200).map((c) => (
            <div key={`${c.from}${c.kind}`} className="flex items-center gap-1">
              <button
                type="button"
                onClick={() => select(v, c.from, c.to)}
                className={clsx(
                  "min-w-0 flex-1 truncate rounded px-1 text-left font-serif hover:bg-hover",
                  c.kind === "ins" ? "text-(--c-fern) underline" : "text-russet line-through",
                )}
              >
                {c.text}
              </button>
              <IconButton icon={Check} size={26} label="Accept" onClick={() => decide([c], true)} />
              <IconButton icon={X} size={26} label="Decline" onClick={() => decide([c], false)} />
            </div>
          ))}
        </section>
      )}
    </div>
  );
}
function Area({
  value,
  onSave,
  on,
  label,
  placeholder,
}: {
  value: string;
  onSave: (v: string) => void;
  on: boolean;
  label: string;
  placeholder: string;
}) {
  const d = useDraft(value, onSave, 500);
  const el = useRef<HTMLTextAreaElement>(null);
  useEffect(() => {
    if (on) el.current?.focus();
  }, [on]);
  return <textarea ref={el} rows={2} aria-label={label} placeholder={placeholder} {...d} className="field my-1 [field-sizing:content]" />;
}

function Snapshots({ n }: { n: Node }) {
  const stamp = useApp((s) => s.snapStamp);
  const [list, setList] = useState<Snapshot[] | null>(null);
  const [name, setName] = useState("");
  // biome-ignore lint/correctness/useExhaustiveDependencies: the stamp says that the list changed
  useEffect(() => {
    void attempt(ipc.snapshots(n.id)).then((l) => l && setList(l));
  }, [n.id, stamp, n.rev]);
  const restore = async (s: Snapshot) => {
    if (await change(() => ipc.snapshotRestore(s.id))) {
      set({ snapStamp: Date.now() });
      say({ tone: "good", text: "The scene is back as it was. The version before that is kept as a snapshot too." });
    }
  };
  return (
    <div className="flex flex-col gap-3.5">
      <Head>Snapshots</Head>
      <form
        className="flex items-end gap-2"
        onSubmit={(e) => {
          e.preventDefault();
          void takeSnapshot(name.trim());
          setName("");
        }}
      >
        <div className="min-w-0 flex-1">
          <Labeled label="Name, if you like">
            {(id) => (
              <input id={id} value={name} onChange={(e) => setName(e.target.value)} placeholder="Before the big cut" className="field" />
            )}
          </Labeled>
        </div>
        <Button type="submit">Take</Button>
      </form>
      {list && !list.length && (
        <p className="text-ink-2">A snapshot keeps this scene exactly as it is now, so you can rewrite without fear and compare later.</p>
      )}
      <ul className="flex flex-col">
        {list?.map((s) => (
          <li key={s.id} className="border-t border-line py-2">
            <div className="flex items-baseline gap-2">
              <span className="min-w-0 flex-1 truncate font-medium">{s.title || (s.auto ? "Kept automatically" : "Snapshot")}</span>
              <span className="num text-sm text-ink-2">{num(s.words)}</span>
            </div>
            <p className="num text-sm text-ink-2">{when(s.created)}</p>
            <div className="mt-1 -ml-2 flex items-center">
              <Button
                tone="quiet"
                className="h-7! px-2!"
                onClick={() =>
                  void saveAll().then(() => openDialog({ type: "compare", id: s.id, other: null, title: s.title || when(s.created) }))
                }
              >
                Compare
              </Button>
              <Button tone="quiet" className="h-7! px-2!" icon={ClockCounterClockwise} onClick={() => void restore(s)}>
                Restore
              </Button>
              <span className="flex-1" />
              <IconButton
                icon={Trash}
                size={26}
                label="Delete this snapshot"
                onClick={() =>
                  openDialog({
                    type: "confirm",
                    title: "Delete this snapshot?",
                    text: `${s.title || "The snapshot"} from ${when(s.created)} will be gone. The scene itself is not touched.`,
                    action: "Delete",
                    danger: true,
                    run: () => void attempt(ipc.snapshotDelete(s.id)).then(() => set({ snapStamp: Date.now() })),
                  })
                }
              />
            </div>
          </li>
        ))}
      </ul>
    </div>
  );
}

function Checks({ n }: { n: Node }) {
  const p = useApp((s) => s.prefs);
  const words = useApp((s) => s.words);
  const rest = useNow((s) => s.rest);
  const [echo, setEcho] = useState(false);
  const [within, setWithin] = useState(60);
  const [found, setFound] = useState<Echo[]>([]);
  const [report, setReport] = useState<Report | null>(null);
  const [busy, setBusy] = useState(false);
  // biome-ignore lint/correctness/useExhaustiveDependencies: looks again after the text changed
  useEffect(() => {
    const view = sheet(n.id)?.view;
    if (!echo) return;
    let old = false;
    void saveAll().then(() =>
      ipc.echoes(n.id, within).then(
        (list) => {
          if (old) return;
          setFound(list);
          const v = sheet(n.id)?.view;
          if (!v) return;
          paint(
            v,
            "echo",
            list.flatMap((e) => {
              const from = linePos(v, e.line, e.at);
              const to = linePos(v, e.line, e.at + e.len);
              return from !== null && to !== null ? [{ from, to, class: e.kind === "double" ? "p-double" : "p-echo" }] : [];
            }),
          );
        },
        (e) => {
          setEcho(false);
          fail(e);
        },
      ),
    );
    return () => {
      old = true;
      if (view) paint(view, "echo", []);
    };
  }, [echo, within, n.id, rest]);
  const groups = new Map<string, Echo[]>();
  for (const e of found) groups.set(`${e.kind}:${e.word}`, [...(groups.get(`${e.kind}:${e.word}`) ?? []), e]);
  const show = (e: Echo) => {
    goTo(n.id, null, (v) => {
      const from = linePos(v, e.line, e.at);
      const to = linePos(v, e.line, e.at + e.len);
      if (from !== null && to !== null) select(v, from, to);
    });
  };
  return (
    <div className="flex flex-col gap-5">
      <section className="flex flex-col gap-2.5">
        <Head>{hasSpelling ? "Spelling" : "Names"}</Head>
        {hasSpelling ? (
          <Toggle
            label="Check spelling as I write"
            hint="Uses the dictionaries in Windows, on this computer."
            value={p.spell}
            onValue={(v) => setPref("spell", v)}
          />
        ) : (
          <p className="text-ink-2">Quillstead has no spell checker on {systemName} yet.</p>
        )}
        <Toggle
          label="Mark names in the text"
          hint="Characters, places and threads from Cast."
          value={p.mentions}
          onValue={(v) => setPref("mentions", v)}
        />
        {words.length > 0 && (
          <details>
            <summary className="rounded text-ink-2 hover:text-ink">{plural(words.length, "word")} added for this book</summary>
            <div className="mt-1.5 flex flex-wrap gap-1">
              {words.map((w) => (
                <span key={w} className="flex h-6 items-center rounded border border-line bg-page pl-1.5">
                  {w}
                  <button
                    type="button"
                    aria-label={`Forget ${w}`}
                    onClick={() => {
                      const next = get().words.filter((x) => x !== w);
                      set({ words: next });
                      void attempt(ipc.metaSet("words", next));
                    }}
                    className="grid size-5 place-items-center text-ink-2 hover:text-ink"
                  >
                    <X size={10} />
                  </button>
                </span>
              ))}
            </div>
          </details>
        )}
      </section>
      <section className="flex flex-col gap-2.5">
        <Head>Repeated words</Head>
        <Toggle label="Mark repeats in this scene" hint="The same word, or a form of it, close together." value={echo} onValue={setEcho} />
        {echo && (
          <>
            <NumberField label="Closer than" unit="words" step={10} min={5} max={400} value={within} onValue={(v) => setWithin(v ?? 60)} />
            {groups.size === 0 && <p className="text-ink-2">No repeats that close together.</p>}
            <ul>
              {[...groups.entries()].map(([k, list]) => (
                <li key={k} className="flex flex-wrap items-center gap-1 border-t border-line/70 py-1">
                  <span className="min-w-0 flex-1 truncate font-serif">
                    {list[0]!.kind === "double" ? `${list[0]!.word} ${list[0]!.word}` : list[0]!.word}
                  </span>
                  {list.slice(0, 6).map((e, i) => (
                    <button
                      key={`${e.line}:${e.at}`}
                      type="button"
                      onClick={() => show(e)}
                      aria-label={`Go to place ${i + 1}`}
                      className="num size-6 rounded text-sm text-moss hover:bg-hover"
                    >
                      {i + 1}
                    </button>
                  ))}
                  {list.length > 6 && <span className="num text-sm text-ink-2">+{list.length - 6}</span>}
                </li>
              ))}
            </ul>
          </>
        )}
      </section>
      <section className="flex flex-col gap-2.5">
        <Head>Habits across the book</Head>
        <Button
          busy={busy}
          onClick={async () => {
            setBusy(true);
            await saveAll();
            const r = await attempt(ipc.habits());
            setBusy(false);
            if (r) setReport(r);
          }}
        >
          {report ? "Count again" : "Count words"}
        </Button>
        {report && <Habits r={report} />}
      </section>
    </div>
  );
}
function Habits({ r }: { r: Report }) {
  const t = treeOf(useApp((s) => s.nodes));
  const nodes = useApp((s) => s.nodes);
  const [more, setMore] = useState(false);
  const own = r.habits.filter((h) => h.habit);
  const rest = r.habits.filter((h) => !h.habit);
  const line = (h: Report["habits"][number]) => (
    <li key={h.word} className="flex h-7 items-center gap-2 border-t border-line/70">
      <span className="min-w-0 flex-1 truncate font-serif">{h.word}</span>
      <span className="num text-sm text-ink-2">{num(h.count)}</span>
      <Menu
        align="end"
        items={() => [
          { head: "Used most in" },
          ...h.scenes.flatMap(([id, c]) => {
            const n = nodes.get(id);
            return n ? [{ label: `${nameOf(n, t)} (${c})`, run: () => goTo(id, "start") }] : [];
          }),
          "-",
          { label: "Add to this book's words", run: () => void learn(h.word) },
        ]}
      >
        <button type="button" className="h-6 rounded px-1.5 text-sm text-moss hover:bg-hover">
          Where
        </button>
      </Menu>
    </li>
  );
  return (
    <>
      <p className="num text-ink-2">
        {num(r.words)} words, {num(r.unique)} different. Sentences of {r.sentence.toFixed(1)} words on average;{" "}
        {Math.round(r.dialogue * 100)}% is dialogue; {num(r.adverbs)} words in -ly.
      </p>
      {own.length > 0 && (
        <div>
          <h4 className="text-sm text-ink-2">Words that often creep in</h4>
          <ul>{own.slice(0, more ? 24 : 10).map(line)}</ul>
        </div>
      )}
      {rest.length > 0 && (
        <div>
          <h4 className="text-sm text-ink-2">Your most used words</h4>
          <ul>{rest.slice(0, more ? 40 : 10).map(line)}</ul>
        </div>
      )}
      {r.phrases.length > 0 && (
        <div>
          <h4 className="text-sm text-ink-2">Phrases you repeat</h4>
          <ul>
            {r.phrases.slice(0, more ? 30 : 8).map(([p, c]) => (
              <li key={p} className="flex h-7 items-center gap-2 border-t border-line/70">
                <span className="min-w-0 flex-1 truncate font-serif">{p}</span>
                <span className="num text-sm text-ink-2">{c}</span>
              </li>
            ))}
          </ul>
        </div>
      )}
      <Button tone="quiet" onClick={() => setMore(!more)}>
        {more ? "Show fewer" : "Show more"}
      </Button>
    </>
  );
}
