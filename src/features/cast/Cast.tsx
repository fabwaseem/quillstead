// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { MapPin, Plus, Spiral, Trash, User, X } from "@phosphor-icons/react";
import clsx from "clsx";
import { type ReactNode, useEffect, useMemo, useState } from "react";
import { change, goTo, refreshMentions, saveAll, undoStep } from "@/app/actions";
import { apply, attempt, get, say, set, useApp } from "@/app/store";
import { Button, COLORS, colorVar, DraftArea, DraftField, Empty, IconButton, Segments, Swatches, useDraft } from "@/components/ui/controls";
import { Menu } from "@/components/ui/overlays";
import { type CastKind, type Entity, ipc, type Node } from "@/lib/ipc";
import { nameOf, treeOf } from "@/lib/tree";
import { plural } from "@/lib/words";

export const KINDS: [CastKind, string, string, typeof User][] = [
  ["character", "Characters", "character", User],
  ["place", "Places", "place", MapPin],
  ["thread", "Threads", "thread", Spiral],
];

/** Where each one appears: found by name, corrected by hand. */
export function useAppearances() {
  const mentions = useApp((s) => s.mentions);
  const links = useApp((s) => s.links);
  return useMemo(() => {
    const m = new Map<string, { count: number; near: string; by: "name" | "hand" }>();
    for (const x of mentions) m.set(`${x.entity}:${x.node}`, { count: x.count, near: x.near, by: "name" });
    for (const l of links) {
      const k = `${l.entity}:${l.node}`;
      if (!l.shown) m.delete(k);
      else if (!m.has(k)) m.set(k, { count: 1, near: "", by: "hand" });
    }
    return m;
  }, [mentions, links]);
}

export async function saveEntity(e: Entity) {
  const r = await attempt(ipc.entitySave(e));
  if (!r) return;
  apply(r.patch);
  refreshMentions();
  return r.id;
}
export async function addEntity(kind: CastKind, name = "") {
  const n = get().cast.filter((e) => e.kind === kind).length;
  const id = await saveEntity({
    id: 0,
    kind,
    name: name || `New ${kind}`,
    aliases: [],
    color: COLORS[(n * 4 + KINDS.findIndex((k) => k[0] === kind)) % COLORS.length]!,
    summary: "",
    notes: "",
    fields:
      kind === "character"
        ? [
            ["Born", ""],
            ["Eyes", ""],
            ["Hair", ""],
            ["Wants", ""],
            ["Fears", ""],
          ]
        : [],
    pos: n,
  });
  if (id) {
    set({ castOpen: id });
    setTimeout(() => document.querySelector<HTMLInputElement>("[data-cast-name]")?.select(), 40);
  }
}

function Sheet({ e }: { e: Entity }) {
  const nodes = useApp((s) => s.nodes);
  const seen = useAppearances();
  const t = treeOf(nodes);
  const save = (c: Partial<Entity>) => void saveEntity({ ...(get().cast.find((x) => x.id === e.id) ?? e), ...c });
  const name = useDraft(e.name, (v) => v.trim() && save({ name: v.trim() }));
  const at = t.scenes.filter((n) => seen.has(`${e.id}:${n.id}`));
  const total = at.reduce((a, n) => a + (seen.get(`${e.id}:${n.id}`)?.count ?? 0), 0);
  const drop = async () => {
    await change(() => ipc.entityDelete(e.id));
    set({ castOpen: null });
    say({ tone: "info", text: `${e.name} was removed.`, action: { label: "Undo", run: () => void undoStep(false) } });
  };
  return (
    <div className="grid min-h-0 flex-1 grid-cols-[minmax(300px,1fr)_minmax(230px,0.8fr)] gap-8 overflow-y-auto px-7 py-5">
      <div className="flex flex-col gap-3.5">
        <div className="flex items-center gap-3">
          <span className="h-8 w-1.5" style={{ background: colorVar(e.color) }} />
          <input
            {...name}
            data-cast-name
            aria-label="Name"
            spellCheck={false}
            onKeyDown={(k) => k.key === "Enter" && k.currentTarget.blur()}
            className="min-w-0 flex-1 rounded bg-transparent px-1 font-serif text-2xl leading-9 font-medium hover:bg-raised focus-visible:bg-raised"
          />
          <IconButton icon={Trash} label={`Remove ${e.name}`} onClick={() => void drop()} />
        </div>
        <DraftField
          label="Also called"
          hint="Separate names with commas. Every one of them is found in the text."
          value={e.aliases.join(", ")}
          onSave={(v) =>
            save({
              aliases: v
                .split(",")
                .map((x) => x.trim())
                .filter(Boolean),
            })
          }
        />
        <DraftArea label="In a line or two" rows={2} value={e.summary} onSave={(summary) => save({ summary })} />
        <div className="flex flex-col gap-1.5">
          <span className="text-sm text-ink-2">Details</span>
          {e.fields.map(([k, v], i) => (
            <Field
              key={i}
              k={k}
              v={v}
              onSave={(pair) => save({ fields: e.fields.map((f, j) => (j === i ? pair : f)) })}
              onDrop={() => save({ fields: e.fields.filter((_, j) => j !== i) })}
            />
          ))}
          <button
            type="button"
            onClick={() => save({ fields: [...e.fields, ["", ""]] })}
            className="inline-flex h-7 items-center gap-1.5 self-start rounded px-2 text-ink-2 hover:bg-hover hover:text-ink"
          >
            <Plus size={14} />
            Add a detail
          </button>
        </div>
        <DraftArea label="Notes" rows={7} value={e.notes} onSave={(notes) => save({ notes })} />
        <div className="flex flex-col gap-1.5">
          <span className="text-sm text-ink-2">Colour in the text and the timeline</span>
          <Swatches value={e.color} onValue={(color) => save({ color })} />
        </div>
      </div>
      <div className="flex min-h-0 flex-col">
        <h3 className="font-serif text-lg font-medium">Appears in</h3>
        <p className="mb-2 text-sm text-ink-2">
          {at.length
            ? `${plural(at.length, "scene")}, named ${plural(total, "time")}`
            : "No scene names them yet. As soon as you write the name, the scene is listed here."}
        </p>
        <ul className="flex flex-col">
          {at.map((n) => {
            const s = seen.get(`${e.id}:${n.id}`)!;
            return (
              <li key={n.id} className="group flex items-start gap-1 border-t border-line/70 py-1.5">
                <button type="button" onClick={() => goTo(n.id, "start")} className="min-w-0 flex-1 rounded px-1 text-left hover:bg-hover">
                  <span className="flex gap-2">
                    <span className="min-w-0 flex-1 truncate font-serif">{nameOf(n, t)}</span>
                    <span className="num text-sm text-ink-2">{s.by === "hand" ? "by hand" : s.count}</span>
                  </span>
                  {s.near && <span className="line-clamp-2 block text-sm text-ink-2">…{s.near}…</span>}
                </button>
                <span className="opacity-0 group-hover:opacity-100 focus-within:opacity-100">
                  <IconButton
                    icon={X}
                    size={24}
                    label="Not in this scene after all"
                    onClick={() => void attempt(ipc.linkSet(e.id, n.id, s.by === "hand" ? null : false)).then((p) => p && apply(p))}
                  />
                </span>
              </li>
            );
          })}
        </ul>
      </div>
    </div>
  );
}
function Field({ k, v, onSave, onDrop }: { k: string; v: string; onSave: (p: [string, string]) => void; onDrop: () => void }) {
  const a = useDraft(k, (x) => onSave([x, v]));
  const b = useDraft(v, (x) => onSave([k, x]));
  return (
    <div className="group flex gap-1.5">
      <input {...a} aria-label="Detail name" placeholder="Eyes" spellCheck={false} className="field w-28! shrink-0" />
      <input {...b} aria-label={k || "Detail"} spellCheck={false} className="field min-w-0 flex-1" />
      <IconButton icon={X} label="Remove this detail" onClick={onDrop} />
    </div>
  );
}

function Timeline() {
  const nodes = useApp((s) => s.nodes);
  const cast = useApp((s) => s.cast);
  const open = useApp((s) => s.castOpen);
  const seen = useAppearances();
  const [order, setOrder] = useState<"told" | "happened">("told");
  const [tip, setTip] = useState<{ n: Node; e?: Entity; x: number; y: number } | null>(null);
  const t = treeOf(nodes);
  const dated = t.scenes.filter((n) => n.storyDate.trim());
  const scenes =
    order === "told" ? t.scenes : [...dated].sort((a, b) => a.storyDate.localeCompare(b.storyDate, undefined, { numeric: true }));
  const rows = KINDS.flatMap(([k]) => cast.filter((e) => e.kind === k));
  const cell = Math.max(9, Math.min(26, Math.floor(1000 / Math.max(1, scenes.length))));
  // Bands: chapters when told, days or years when it happened.
  const bands: { from: number; to: number; label: string }[] = [];
  scenes.forEach((n, i) => {
    const c = t.chapterOf(n.id);
    const label = order === "told" ? (c ? (t.number(c.id) ? String(t.number(c.id)) : nameOf(c, t)) : "") : n.storyDate;
    const last = bands.at(-1);
    if (last?.label === label) last.to = i + 1;
    else bands.push({ from: i, to: i + 1, label });
  });
  const max = Math.max(1, ...[...seen.values()].map((s) => s.count));
  if (!rows.length || !t.scenes.length) return null;
  return (
    <section aria-label="Timeline" className="flex max-h-[46%] min-h-40 shrink-0 flex-col border-t border-line-strong bg-raised">
      <header className="flex h-10 shrink-0 items-center gap-3 px-4">
        <h2 className="font-serif text-lg font-medium">Timeline</h2>
        <Segments
          label="Order of scenes"
          value={order}
          options={[
            ["told", "As told"],
            ["happened", "As it happened"],
          ]}
          onValue={setOrder}
        />
        <p className="min-w-0 flex-1 truncate text-sm text-ink-2">
          {order === "happened" && dated.length < t.scenes.length
            ? `${plural(t.scenes.length - dated.length, "scene")} without a story date ${t.scenes.length - dated.length === 1 ? "is" : "are"} left out. Add dates in the outline.`
            : "Taller marks mean the name comes up more often. Click one to go there."}
        </p>
      </header>
      {scenes.length ? (
        <div className="min-h-0 flex-1 overflow-auto" onMouseLeave={() => setTip(null)}>
          <div className="relative pb-3" style={{ width: 176 + scenes.length * cell + 24 }}>
            <div className="sticky top-0 z-20 flex h-6 bg-raised text-xs text-ink-2">
              <span className="sticky left-0 z-10 w-44 shrink-0 bg-raised pl-4">{order === "told" ? "Chapter" : "Date"}</span>
              {bands.map((b, i) => (
                <span
                  key={b.from}
                  className={clsx("num shrink-0 overflow-hidden pl-1 text-ellipsis whitespace-nowrap", i % 2 ? "" : "bg-hover/60")}
                  style={{ width: (b.to - b.from) * cell }}
                  title={b.label}
                >
                  {(b.to - b.from) * cell > 14 ? b.label : ""}
                </span>
              ))}
            </div>
            {rows.map((e, r) => (
              <div
                key={e.id}
                className={clsx("flex h-7 items-stretch", r && rows[r - 1]!.kind !== e.kind && "mt-2", open === e.id && "bg-moss-soft/60")}
              >
                <button
                  type="button"
                  onClick={() => set({ castOpen: e.id })}
                  className="sticky left-0 z-10 flex w-44 shrink-0 items-center gap-2 bg-raised pr-2 pl-4 text-left hover:bg-hover"
                >
                  <span className="size-2 shrink-0 rounded-full" style={{ background: colorVar(e.color) }} />
                  <span className="truncate">{e.name}</span>
                </button>
                <svg
                  width={scenes.length * cell}
                  height="28"
                  role="img"
                  aria-label={`${e.name}: ${plural(scenes.filter((n) => seen.has(`${e.id}:${n.id}`)).length, "scene")}`}
                  className="shrink-0"
                  onMouseMove={(m) => {
                    const i = Math.floor((m.clientX - m.currentTarget.getBoundingClientRect().left) / cell);
                    const n = scenes[i];
                    if (n) setTip({ n, e: seen.has(`${e.id}:${n.id}`) ? e : undefined, x: m.clientX, y: m.clientY });
                  }}
                  onClick={(m) => {
                    const n = scenes[Math.floor((m.clientX - m.currentTarget.getBoundingClientRect().left) / cell)];
                    if (n) goTo(n.id, "start");
                  }}
                >
                  {bands.map((b, i) =>
                    i % 2 ? null : (
                      <rect key={b.from} x={b.from * cell} width={(b.to - b.from) * cell} height="28" fill="var(--hover)" opacity="0.4" />
                    ),
                  )}
                  <path d={`M0 27.5H${scenes.length * cell}`} stroke="var(--line)" />
                  {scenes.map((n, i) => {
                    const s = seen.get(`${e.id}:${n.id}`);
                    if (!s) return null;
                    const h = 6 + 18 * Math.sqrt(s.count / max);
                    return (
                      <rect
                        key={n.id}
                        x={i * cell + 1}
                        y={27 - h}
                        width={cell - 2}
                        height={h}
                        fill={s.by === "hand" ? "none" : colorVar(e.color)}
                        stroke={colorVar(e.color)}
                        strokeWidth={s.by === "hand" ? 1.5 : 0}
                      />
                    );
                  })}
                </svg>
              </div>
            ))}
          </div>
        </div>
      ) : (
        <p className="px-4 pb-4 text-ink-2">
          No scene has a story date yet. Give scenes a date in the outline or the side panel, and this shows the story in the order it
          happened.
        </p>
      )}
      {tip && (
        <div
          className="pointer-events-none fixed z-50 max-w-72 rounded bg-ink px-2 py-1 text-sm text-wall shadow-float"
          style={{ left: Math.min(tip.x + 12, window.innerWidth - 290), top: tip.y - 40 }}
        >
          {nameOf(tip.n, t)}
          {tip.e && `: ${plural(seen.get(`${tip.e.id}:${tip.n.id}`)?.count ?? 1, "mention")}`}
          {tip.n.storyDate && `, ${tip.n.storyDate}`}
        </div>
      )}
    </section>
  );
}

export function Cast() {
  const cast = useApp((s) => s.cast);
  const id = useApp((s) => s.castOpen);
  const e = cast.find((x) => x.id === id) ?? cast[0];
  const seen = useAppearances();
  useEffect(() => {
    void saveAll().then(() => refreshMentions(0));
  }, []);
  const count = (x: Entity) => {
    let n = 0;
    for (const k of seen.keys()) if (k.startsWith(`${x.id}:`)) n++;
    return n;
  };
  const add: ReactNode = (
    <Menu items={() => KINDS.map(([k, , one]) => ({ label: `New ${one}`, run: () => void addEntity(k) }))}>
      <Button icon={Plus}>Add</Button>
    </Menu>
  );
  if (!e)
    return (
      <div className="grid flex-1 place-items-center">
        <Empty
          title="Who is in this story?"
          action={KINDS.map(([k, , one]) => (
            <Button key={k} tone={k === "character" ? "main" : "plain"} onClick={() => void addEntity(k)}>{`New ${one}`}</Button>
          ))}
        >
          Add characters, places and plot threads. Quillstead finds their names in the text and draws where each one appears.
        </Empty>
      </div>
    );
  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="flex min-h-0 flex-1">
        <nav
          aria-label="Characters, places and threads"
          className="flex w-60 shrink-0 flex-col overflow-y-auto border-r border-line px-2 py-3"
        >
          <div className="mb-1 px-1">{add}</div>
          {KINDS.map(([k, many, , I]) => {
            const list = cast.filter((x) => x.kind === k);
            return (
              <section key={k} className="mt-3">
                <h2 className="flex items-center gap-1.5 px-2 pb-1 text-sm text-ink-2">
                  <I size={14} />
                  {many}
                </h2>
                {list.map((x) => (
                  <button
                    key={x.id}
                    type="button"
                    aria-current={x.id === e.id || undefined}
                    onClick={() => set({ castOpen: x.id })}
                    className={clsx(
                      "flex h-7 w-full items-center gap-2 rounded px-2 text-left",
                      x.id === e.id ? "bg-moss-soft" : "hover:bg-hover",
                    )}
                  >
                    <span className="size-2 shrink-0 rounded-full" style={{ background: colorVar(x.color) }} />
                    <span className="min-w-0 flex-1 truncate">{x.name}</span>
                    <span className="num text-sm text-ink-2">{count(x) || ""}</span>
                  </button>
                ))}
                {!list.length && <p className="px-2 text-sm text-ink-2">None yet</p>}
              </section>
            );
          })}
        </nav>
        <Sheet key={e.id} e={e} />
      </div>
      <Timeline />
    </div>
  );
}
