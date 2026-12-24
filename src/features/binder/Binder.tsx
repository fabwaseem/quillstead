// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { CaretDown, CaretRight, File, Folder, NotePencil, Plus, Trash } from "@phosphor-icons/react";
import { useVirtualizer } from "@tanstack/react-virtual";
import clsx from "clsx";
import { type CSSProperties, type KeyboardEvent, type PointerEvent, useEffect, useMemo, useRef, useState } from "react";
import * as a from "@/app/actions";
import { get, set, useApp } from "@/app/store";
import { IconButton, Tip } from "@/components/ui/controls";
import { Context, type Entry, Menu } from "@/components/ui/overlays";
import type { Node } from "@/lib/ipc";
import { spineMm, wordsPerPage } from "@/lib/pages";
import { keyText, mod } from "@/lib/system";
import { nameOf, treeOf } from "@/lib/tree";
import { num, plural } from "@/lib/words";
import { sceneMenu } from "./menu";
import { bookRows, type Drop, dropAt, noteRows, type Row } from "./rows";

const STATUS_FILL: Record<string, number> = { idea: 0.12, draft: 0.4, revised: 0.72, final: 1 };

/** How far a scene is along, as a small disc that fills up. */
export function StatusDot({ status }: { status: string }) {
  const f = STATUS_FILL[status];
  if (f === undefined) return null;
  return (
    <svg width="11" height="11" viewBox="0 0 12 12" className="shrink-0" role="img" aria-label={status}>
      <circle cx="6" cy="6" r="5" fill="none" stroke="currentColor" strokeWidth="1.2" />
      <circle
        cx="6"
        cy="6"
        r="2.5"
        fill="none"
        stroke="currentColor"
        strokeWidth="5"
        strokeDasharray={`${f * 15.708} 15.708`}
        transform="rotate(-90 6 6)"
      />
    </svg>
  );
}

function toggle(id: number, shut?: boolean) {
  set((s) => {
    const n = new Set(s.shut);
    if (shut ?? !n.has(id)) n.add(id);
    else n.delete(id);
    return { shut: n };
  });
  a.rememberView(true);
}

const drag: { moving: number[]; on: boolean } = { moving: [], on: false };

function useList(rows: Row[], list: "book" | "notes") {
  const box = useRef<HTMLDivElement>(null);
  const nodes = useApp((s) => s.nodes);
  const sel = useApp((s) => s.sel);
  const here = useApp((s) => s.here);
  const [renaming, rename] = useState<number | null>(null);
  const [drop, setDrop] = useState<Drop | null>(null);
  const [ghost, setGhost] = useState<{ x: number; y: number; text: string } | null>(null);
  const t = treeOf(nodes);
  const v = useVirtualizer({
    count: rows.length,
    getScrollElement: () => box.current,
    estimateSize: (i) => rows[i]!.height,
    getItemKey: (i) => rows[i]!.key,
    overscan: 12,
  });
  // biome-ignore lint/correctness/useExhaustiveDependencies: heights come from the rows
  useEffect(() => v.measure(), [rows]);
  const live = useRef({ rows });
  live.current = { rows };

  // The caret's scene stays in sight as the writer moves through the book.
  const seen = useRef<number | null>(null);
  useEffect(() => {
    if (here === seen.current) return;
    seen.current = here;
    const i = rows.findIndex((r) => r.node?.id === here);
    if (i >= 0) v.scrollToIndex(i, { align: "auto" });
  }, [here, rows, v]);

  const pick = (r: Row, e: { ctrlKey: boolean; metaKey: boolean; shiftKey: boolean }) => {
    const id = r.node?.id;
    if (id === undefined) return;
    if (mod(e)) return set({ sel: sel.includes(id) ? sel.filter((x) => x !== id) : [...sel, id] });
    if (e.shiftKey && sel.length) {
      const from = rows.findIndex((x) => x.node?.id === sel[0]);
      const to = rows.indexOf(r);
      // Only things of one kind can be handled together.
      const run = rows.slice(Math.min(from, to), Math.max(from, to) + 1).filter((x) => x.node?.kind === nodes.get(sel[0]!)?.kind);
      return set({ sel: [sel[0]!, ...run.map((x) => x.node!.id).filter((x) => x !== sel[0])] });
    }
    a.goTo(id);
  };

  const down = (r: Row, e: PointerEvent) => {
    if (e.button !== 0 || !r.node || renaming !== null || (e.target as HTMLElement).closest("[data-fold]")) return;
    const start = { x: e.clientX, y: e.clientY };
    const id = r.node.id;
    let scroll = 0;
    // Kept here as well: the button can come up before the screen has caught up.
    let target: Drop | null = null;
    const aim = (d: Drop | null) => {
      target = d;
      setDrop(d);
    };
    const move = (m: globalThis.PointerEvent) => {
      if (!drag.on) {
        if (Math.hypot(m.clientX - start.x, m.clientY - start.y) < 5) return;
        const chosen = get().sel.includes(id) ? get().sel : [id];
        const order = new Map(live.current.rows.map((x, i) => [x.node?.id, i]));
        drag.moving = [...chosen].sort((x, y) => (order.get(x) ?? 0) - (order.get(y) ?? 0));
        drag.on = true;
      }
      const moving = drag.moving.map((i) => get().nodes.get(i)).filter((n): n is Node => !!n);
      setGhost({
        x: m.clientX,
        y: m.clientY,
        text: moving.length > 1 ? `${moving.length} ${moving[0]!.kind}s` : nameOf(moving[0]!, treeOf(get().nodes)),
      });
      const el = box.current;
      if (!el) return;
      const b = el.getBoundingClientRect();
      scroll = m.clientY < b.top + 26 ? -9 : m.clientY > b.bottom - 26 ? 9 : 0;
      if (m.clientX < b.left - 40 || m.clientX > b.right + 40) return aim(null);
      const y = m.clientY - b.top + el.scrollTop;
      const item = v.getVirtualItemForOffset(y);
      if (!item) return aim(null);
      aim(dropAt(live.current.rows, item.index, y - item.start > Math.min(item.size, 28) / 2, moving, treeOf(get().nodes)));
    };
    const tick = setInterval(() => scroll && box.current?.scrollBy(0, scroll), 16);
    const end = (go: boolean) => {
      clearInterval(tick);
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      window.removeEventListener("keydown", esc, true);
      const d = target;
      const was = drag.on;
      drag.on = false;
      setGhost(null);
      setDrop(null);
      if (go && was && d) void a.moveNodes(drag.moving, d.parent, d.at);
      if (was) window.addEventListener("click", (c) => c.stopPropagation(), { capture: true, once: true });
      setTimeout(() => window.dispatchEvent(new Event("drag-done")), 0);
    };
    const up = () => end(true);
    const esc = (k: globalThis.KeyboardEvent) => {
      if (k.key !== "Escape") return;
      k.stopPropagation();
      end(false);
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
    window.addEventListener("keydown", esc, true);
  };

  const keys = (e: KeyboardEvent) => {
    if (renaming !== null) return;
    const cur = sel.at(-1);
    const i = rows.findIndex((r) => r.node?.id === cur);
    const to = (j: number, dir: number) => {
      let k = j;
      while (rows[k] && !rows[k]!.node) k += dir;
      const r = rows[k];
      if (r?.node) {
        a.goTo(r.node.id);
        v.scrollToIndex(k, { align: "auto" });
      }
    };
    const n = i >= 0 ? rows[i]!.node : undefined;
    if (e.altKey && n && (e.key === "ArrowUp" || e.key === "ArrowDown")) {
      const sib = t.kids(n.parent, n.section);
      const at = sib.findIndex((s) => s.id === n.id);
      if (e.key === "ArrowUp" && at > 0) void a.moveNodes([n.id], n.parent, at - 1);
      else if (e.key === "ArrowDown" && at < sib.length - 1) void a.moveNodes([n.id], n.parent, at + 2);
    } else if (mod(e) || e.altKey) return;
    else if (e.key === "ArrowDown") to(i + 1, 1);
    else if (e.key === "ArrowUp") to(i < 0 ? 0 : i - 1, -1);
    else if (e.key === "Home") to(0, 1);
    else if (e.key === "End") to(rows.length - 1, -1);
    else if (e.key === "ArrowLeft" && n) {
      if (!rows[i]!.shut && ["chapter", "part", "folder"].includes(n.kind)) toggle(n.id, true);
      else if (n.parent !== null) a.goTo(n.parent);
    } else if (e.key === "ArrowRight" && n) toggle(n.id, false);
    else if (e.key === "Enter" && n) a.goTo(n.id, "start");
    else if (e.key === "F2" && n) rename(n.id);
    else if (e.key === "Delete" && sel.length) void a.trashNodes(sel).then(() => box.current?.focus());
    else return;
    e.preventDefault();
  };
  return { box, v, sel, here, nodes, t, renaming, rename, drop, ghost, pick, down, keys, list };
}
type List = ReturnType<typeof useList>;

function Title({ l, r, className }: { l: List; r: Row; className?: string }) {
  if (r.node && l.renaming === r.node.id) {
    const n = r.node;
    const done = (v: string | null) => {
      l.rename(null);
      if (v !== null && v.trim() !== n.title) void a.changeNode([n.id], { title: v.trim() });
      l.box.current?.focus();
    };
    return (
      <input
        // biome-ignore lint/a11y/noAutofocus: the writer just asked to rename this
        autoFocus
        aria-label="New name"
        defaultValue={n.title}
        spellCheck={false}
        onFocus={(e) => e.currentTarget.select()}
        onBlur={(e) => done(e.currentTarget.value)}
        onKeyDown={(e) => {
          e.stopPropagation();
          if (e.key === "Enter") done(e.currentTarget.value);
          if (e.key === "Escape") done(null);
        }}
        className="field h-6! min-w-0 flex-1 px-1.5!"
      />
    );
  }
  return <span className={clsx("min-w-0 flex-1 truncate", className)}>{r.label}</span>;
}

function Fold({ r }: { r: Row }) {
  const I = r.shut ? CaretRight : CaretDown;
  return (
    <button
      type="button"
      data-fold
      tabIndex={-1}
      aria-label={r.shut ? "Unfold" : "Fold"}
      onClick={(e) => {
        e.stopPropagation();
        toggle(r.of);
      }}
      className="grid size-5 shrink-0 place-items-center rounded text-ink-2 hover:bg-hover"
    >
      <I size={12} weight="bold" />
    </button>
  );
}

const EDGES: CSSProperties = { background: "repeating-linear-gradient(to bottom, var(--leaf-a) 0 1.5px, var(--leaf-b) 1.5px 2.5px)" };

function Line({ l, i, r }: { l: List; i: number; r: Row }) {
  const id = r.node?.id;
  const on = id !== undefined && l.sel.includes(id);
  const hereOf =
    l.here === null
      ? undefined
      : (l.t.chapterOf(l.here)?.id ??
        (l.nodes.get(l.here)?.section === "front" ? -1 : l.nodes.get(l.here)?.section === "back" ? -2 : undefined));
  const out = r.of === hereOf;
  const d = l.drop?.row === i ? l.drop.side : null;
  const note = r.type === "note";
  const words = r.node ? l.t.words(r.node.id) : 0;
  return (
    <div
      role="treeitem"
      aria-selected={on}
      aria-level={r.depth + 1}
      aria-expanded={["chapter", "part", "head"].includes(r.type) || r.node?.kind === "folder" ? !r.shut : undefined}
      tabIndex={-1}
      data-node={id}
      onPointerDown={(e) => l.down(r, e)}
      onClick={(e) => (r.node ? l.pick(r, e) : toggle(r.of))}
      onDoubleClick={() => r.node && a.goTo(r.node.id, "start")}
      style={{ height: r.height, paddingLeft: note ? r.depth * 14 : undefined }}
      className={clsx("group relative", !note && "transition-[margin] duration-200", !note && (out ? "mr-0 ml-3" : "mr-3 ml-0"))}
    >
      <div
        className={clsx(
          "relative flex h-full flex-col overflow-hidden",
          !note && "border-x border-line bg-page",
          !note && r.first && "rounded-tl-[7px] border-t",
          !note && r.last && "rounded-bl-[7px] border-b",
          r.type === "part" && "rounded-r-[1px] bg-raised",
          r.node && !r.node.include && "text-ink-2",
          d === "into" && "outline-2 -outline-offset-2 outline-flame",
        )}
      >
        <div
          className={clsx(
            "flex min-h-0 flex-1 items-center gap-1 pr-2",
            r.type === "leaf" || r.type === "matter" ? "pl-7" : note ? "rounded pl-1" : "pl-1",
            on ? "bg-moss-soft" : "group-hover:bg-raised",
            note && !on && "group-hover:bg-hover",
          )}
        >
          {["chapter", "part", "head"].includes(r.type) || r.node?.kind === "folder" ? <Fold r={r} /> : null}
          {note && r.node?.kind === "note" && <File size={14} className="ml-1 shrink-0 text-ink-2" />}
          {r.type === "chapter" && r.node && l.t.number(r.node.id) !== undefined && (
            <span className="num shrink-0 text-sm text-ink-2">{l.t.number(r.node.id)}</span>
          )}
          <Title
            l={l}
            r={r}
            className={clsx(
              r.type === "chapter" && "font-serif text-[15.5px] font-medium",
              r.type === "part" && "font-serif text-[15.5px] text-candle italic",
              r.type === "head" && "text-sm text-ink-2",
              r.node && !r.node.include && "line-through decoration-line-strong",
            )}
          />
          {r.node?.status && r.type === "leaf" && (
            <span className="text-moss group-hover:hidden">
              <StatusDot status={r.node.status} />
            </span>
          )}
          {(r.type === "chapter" || r.type === "leaf" || r.type === "part") && l.renaming !== id && (
            <span className="num shrink-0 hidden text-xs text-ink-2 group-hover:inline">{num(words)}</span>
          )}
        </div>
        {r.edge > 0 && <div style={{ height: r.edge, ...EDGES }} className="shrink-0 border-t border-line" />}
      </div>
      {/* The ribbon lies along the gathering that is being written. */}
      {out && !note && (
        <span
          className={clsx("absolute -left-3 w-2 bg-flame", r.first ? "top-1.5" : "top-0", r.last ? "bottom-1.5" : "bottom-0")}
          style={r.last ? { clipPath: "polygon(0 0,100% 0,100% 100%,50% calc(100% - 5px),0 100%)" } : undefined}
        />
      )}
      {d && d !== "into" && (
        <span
          className={clsx(
            "pointer-events-none absolute inset-x-0 z-10 h-[3px] rounded bg-flame",
            d === "before" ? "-top-[1.5px]" : "-bottom-[1.5px]",
          )}
        />
      )}
    </div>
  );
}

function Lines({ l, rows, label }: { l: List; rows: Row[]; label: string }) {
  return (
    <div
      ref={l.box}
      role="tree"
      aria-label={label}
      aria-multiselectable="true"
      tabIndex={0}
      data-tree={l.list}
      onKeyDown={l.keys}
      className="min-h-0 overflow-x-hidden overflow-y-auto focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-candle"
    >
      <div style={{ height: l.v.getTotalSize(), position: "relative" }}>
        {l.v.getVirtualItems().map((x) => {
          const r = rows[x.index]!;
          return (
            <div key={x.key} style={{ position: "absolute", insetInline: 0, top: 0, transform: `translateY(${x.start}px)` }}>
              {r.node ? (
                <Context
                  items={() =>
                    r.section === "notes"
                      ? noteMenu(r.node!, () => l.rename(r.node!.id))
                      : sceneMenu(r.node!, { rename: () => l.rename(r.node!.id) })
                  }
                  render={<div />}
                >
                  <Line l={l} i={x.index} r={r} />
                </Context>
              ) : (
                <Line l={l} i={x.index} r={r} />
              )}
            </div>
          );
        })}
      </div>
      {l.ghost && (
        <div
          className="pointer-events-none fixed z-50 max-w-56 truncate rounded border border-line bg-raised px-2.5 py-1 font-serif shadow-float"
          style={{ left: l.ghost.x + 14, top: l.ghost.y + 8 }}
        >
          {l.ghost.text}
        </div>
      )}
    </div>
  );
}

const noteMenu = (n: Node, rename: () => void): Entry[] => [
  { label: "Open", keys: "Enter", run: () => a.goTo(n.id, "start"), off: n.kind === "folder" },
  { label: "Rename", keys: "F2", run: rename },
  "-",
  { label: "New note", run: () => void a.addNode("note", n.kind === "folder" ? { into: n.id } : { after: n.id }) },
  { label: "New folder", run: () => void a.addNode("folder", { into: null, title: "New folder" }) },
  { label: "Duplicate", run: () => void a.duplicateNode(n.id), off: n.kind === "folder" },
  "-",
  { label: "Move to Trash", keys: "Delete", danger: true, run: () => void a.trashNodes([n.id]) },
];

const PAGES: ["front" | "back", string, string][] = [
  ["front", "half", "Half title"],
  ["front", "title", "Title page"],
  ["front", "copyright", "Copyright"],
  ["front", "dedication", "Dedication"],
  ["front", "epigraph", "Epigraph"],
  ["front", "contents", "Contents"],
  ["front", "foreword", "Foreword"],
  ["back", "acknowledgements", "Acknowledgements"],
  ["back", "author", "About the author"],
  ["back", "also", "Also by the author"],
];

export function addMenu(): Entry[] {
  const has = new Set([...get().nodes.values()].filter((n) => n.trashed === null).map((n) => n.role));
  const page = ([section, role, title]: (typeof PAGES)[number]): Entry => ({
    label: title,
    off: has.has(role),
    run: () => void a.addNode("page", { section, role, title, into: null }),
  });
  return [
    { label: "New scene", keys: keyText("Ctrl+Enter"), run: () => void a.addNode("scene") },
    { label: "New chapter", keys: keyText("Ctrl+Shift+Enter"), run: () => void a.addNode("chapter") },
    { label: "New part", run: () => void a.addNode("part") },
    "-",
    { head: "Front matter" },
    ...PAGES.filter((p) => p[0] === "front").map(page),
    { head: "Back matter" },
    ...PAGES.filter((p) => p[0] === "back").map(page),
    { label: "Another page", run: () => void a.addNode("page", { section: "back", into: null, title: "New page" }) },
  ];
}

export function Binder() {
  const nodes = useApp((s) => s.nodes);
  const shut = useApp((s) => s.shut);
  const design = useApp((s) => s.design);
  const laid = useApp((s) => s.laid);
  const title = useApp((s) => s.book?.title);
  const t = treeOf(nodes);
  const wpp = wordsPerPage(design);
  const rows = useMemo(() => bookRows(t, shut, wpp), [t, shut, wpp]);
  const notes = useMemo(() => noteRows(t, shut), [t, shut]);
  const book = useList(rows, "book");
  const papers = useList(notes, "notes");
  const [trash, setTrash] = useState(false);
  const pages = laid?.pages ?? Math.round(t.total / wpp) + (t.total ? 8 : 0);
  return (
    <aside aria-label="Binder" className="tools flex h-full min-h-0 flex-col gap-3 py-3 pr-1 pl-3">
      {/* A sewn book lying on its side. It gets thicker as the story gets longer. */}
      <section className="flex min-h-0 flex-[0_1_auto] flex-col" aria-label="The book">
        <div className="mr-1 flex h-9 shrink-0 items-center gap-1 rounded-r-[4px] rounded-l-[9px] bg-(--cloth) pr-1 pl-3 text-(--cloth-ink) shadow-[inset_0_-2px_0_var(--cloth-edge)]">
          <span className="min-w-0 flex-1 truncate font-serif tracking-wide">{title}</span>
          <Menu items={addMenu} align="end">
            <button
              type="button"
              aria-label="Add to the book"
              className="grid size-7 shrink-0 place-items-center rounded hover:bg-(--cloth-edge)"
            >
              <Plus size={16} />
            </button>
          </Menu>
        </div>
        <div className="flex min-h-0 flex-col border-l-[5px] border-(--cloth) py-0.5 pl-1">
          <Lines l={book} rows={rows} label="The book" />
        </div>
        <Tip label={laid ? "As last laid out in Make the book" : "An estimate until the book is laid out"} side="right">
          <div className="num mr-1 flex h-7 shrink-0 items-center justify-between rounded-r-[4px] rounded-l-[9px] bg-(--cloth) px-3 text-sm text-(--cloth-ink) shadow-[inset_0_2px_0_var(--cloth-edge)]">
            <span>
              {laid ? "" : "about "}
              {plural(pages, "page")}
            </span>
            <span>spine {laid?.spine ?? spineMm(pages)} mm</span>
          </div>
        </Tip>
      </section>
      <section className="flex max-h-[34%] min-h-16 shrink-0 flex-col" aria-label="Notes">
        <div className="flex h-7 shrink-0 items-center pr-1 pl-1 text-sm text-ink-2">
          <NotePencil size={15} className="mr-1.5" />
          <span className="flex-1">Notes and research</span>
          <IconButton
            icon={Folder}
            label="New folder"
            size={26}
            onClick={() => void a.addNode("folder", { into: null, title: "New folder" })}
          />
          <IconButton
            icon={Plus}
            label="New note"
            keys={keyText("Ctrl+Shift+N")}
            size={26}
            onClick={() => void a.addNode("note", { into: null })}
          />
        </div>
        {notes.length ? (
          <Lines l={papers} rows={notes} label="Notes and research" />
        ) : (
          <p className="px-1 text-sm text-ink-2">Keep ideas and research here. Notes never end up in the finished book.</p>
        )}
      </section>
      {t.trash.length > 0 && (
        <section className="flex max-h-[26%] shrink-0 flex-col" aria-label="Trash">
          <div className="flex h-7 shrink-0 items-center text-sm text-ink-2">
            <button
              type="button"
              aria-expanded={trash}
              onClick={() => setTrash(!trash)}
              className="flex h-7 flex-1 items-center gap-1.5 rounded px-1 text-left hover:bg-hover"
            >
              <Trash size={15} />
              Trash
              <span className="num">{t.trash.length}</span>
              {trash ? <CaretDown size={11} /> : <CaretRight size={11} />}
            </button>
            {trash && (
              <button type="button" className="h-7 rounded px-2 hover:bg-hover" onClick={a.emptyTrash}>
                Empty
              </button>
            )}
          </div>
          {trash && (
            <ul className="min-h-0 overflow-y-auto">
              {t.trash.map((n) => (
                <li key={n.id} className="group flex h-7 items-center gap-2 rounded pr-1 pl-6 hover:bg-hover">
                  <span className="min-w-0 flex-1 truncate">{nameOf(n, t)}</span>
                  <button
                    type="button"
                    className="h-6 rounded px-1.5 text-sm text-moss underline-offset-4 hover:underline"
                    onClick={() => void a.restoreNode(n.id)}
                  >
                    Put back
                  </button>
                </li>
              ))}
            </ul>
          )}
        </section>
      )}
    </aside>
  );
}
