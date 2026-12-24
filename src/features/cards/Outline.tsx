// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { useVirtualizer } from "@tanstack/react-virtual";
import clsx from "clsx";
import { useMemo, useRef } from "react";
import * as a from "@/app/actions";
import { set, useApp } from "@/app/store";
import { Button, Empty, useDraft } from "@/components/ui/controls";
import { Context } from "@/components/ui/overlays";
import { sceneMenu } from "@/features/binder/menu";
import type { Node, NodeChange } from "@/lib/ipc";
import { nameOf, type Tree, treeOf } from "@/lib/tree";
import { num } from "@/lib/words";
import { LabelChoice, PovChoice, StatusChoice } from "./shared";

const GRID = "grid grid-cols-[minmax(220px,1.4fr)_minmax(150px,2fr)_122px_96px_106px_122px_52px_56px] items-center";
const plain =
  "h-7 w-full min-w-0 truncate rounded border border-transparent bg-transparent px-1.5 hover:border-line focus-visible:border-candle focus-visible:bg-page";

function Cell({
  value,
  onSave,
  label,
  placeholder,
  className,
}: {
  value: string;
  onSave: (v: string) => void;
  label: string;
  placeholder?: string;
  className?: string;
}) {
  const d = useDraft(value, onSave, 4000);
  return (
    <input
      {...d}
      aria-label={label}
      placeholder={placeholder}
      spellCheck={false}
      className={clsx(plain, className)}
      onKeyDown={(e) => {
        const dir = e.key === "ArrowDown" || e.key === "Enter" ? 1 : e.key === "ArrowUp" ? -1 : 0;
        if (!dir) return;
        // Up and down move along the column, as in any table.
        e.preventDefault();
        const row = e.currentTarget.closest("[data-row]");
        let next = row?.parentElement?.querySelector(`[data-row="${Number((row as HTMLElement).dataset.row) + dir}"]`);
        if (!next?.querySelector(`[aria-label="${label}"]`))
          next = row?.parentElement?.querySelector(`[data-row="${Number((row as HTMLElement).dataset.row) + dir * 2}"]`);
        next?.querySelector<HTMLInputElement>(`[aria-label="${label}"]`)?.focus();
      }}
    />
  );
}

function Row({ n, i, t, depth }: { n: Node; i: number; t: Tree; depth: number }) {
  const on = useApp((s) => s.sel.includes(n.id));
  const save = (c: NodeChange) => void a.changeNode([n.id], c);
  const words = t.words(n.id);
  const scene = n.kind === "scene";
  return (
    <Context
      items={() => sceneMenu(n)}
      render={
        <div
          data-row={i}
          onClick={() => set({ sel: [n.id], ...(scene ? { here: n.id } : {}) })}
          className={clsx(
            GRID,
            "h-9 border-b border-line/70 px-3",
            on ? "bg-moss-soft" : scene ? "hover:bg-raised" : "bg-raised/60 hover:bg-raised",
            !n.include && "text-ink-2",
          )}
        />
      }
    >
      <div className={clsx("flex min-w-0 items-center pr-2", !scene && !n.synopsis && "col-span-2")} style={{ paddingLeft: depth * 16 }}>
        {t.number(n.id) !== undefined && <span className="num shrink-0 pr-0.5 text-sm text-ink-2">{t.number(n.id)}</span>}
        <Cell
          label="Title"
          value={n.title}
          placeholder={nameOf(n, t)}
          onSave={(title) => save({ title })}
          className={clsx("font-serif", !scene && "font-medium", n.kind === "part" && "text-candle italic")}
        />
      </div>
      {(scene || n.synopsis) && (
        <Cell label="Synopsis" value={n.synopsis} placeholder="What happens here?" onSave={(synopsis) => save({ synopsis })} />
      )}
      {scene ? (
        <>
          <div className="pr-2 [&_.field]:h-7 [&_.field]:border-transparent [&_.field]:bg-transparent [&_.field:hover]:border-line">
            <PovChoice node={n} bare />
          </div>
          <Cell label="Story date" value={n.storyDate} placeholder="Any date" onSave={(storyDate) => save({ storyDate })} className="num" />
          <div className="pr-2 [&_.field]:h-7 [&_.field]:border-transparent [&_.field]:bg-transparent [&_.field:hover]:border-line">
            <StatusChoice node={n} bare />
          </div>
          <div className="pr-2 [&_.field]:h-7 [&_.field]:border-transparent [&_.field]:bg-transparent [&_.field:hover]:border-line">
            <LabelChoice node={n} bare />
          </div>
        </>
      ) : (
        <div className="col-span-4" />
      )}
      <span className="num pr-1.5 text-right">{num(words)}</span>
      <Cell
        label="Target"
        value={n.target ? String(n.target) : ""}
        placeholder="–"
        onSave={(v) => save({ target: Math.max(0, Math.min(1e6, Math.round(Number(v.replace(/\D/g, "")) || 0))) })}
        className="num text-right"
      />
    </Context>
  );
}

export function Outline() {
  const nodes = useApp((s) => s.nodes);
  const t = treeOf(nodes);
  const box = useRef<HTMLDivElement>(null);
  const rows = useMemo(() => {
    const out: { n: Node; depth: number }[] = [];
    const walk = (n: Node, depth: number) => {
      out.push({ n, depth });
      for (const k of t.kids(n.id)) walk(k, depth + 1);
    };
    for (const n of t.kids(null)) walk(n, 0);
    return out;
  }, [t]);
  const v = useVirtualizer({
    count: rows.length,
    getScrollElement: () => box.current,
    estimateSize: () => 36,
    getItemKey: (i) => rows[i]!.n.id,
    overscan: 10,
  });
  if (!rows.length)
    return (
      <Empty
        title="The outline is empty"
        action={
          <Button tone="main" onClick={() => void a.addNode("chapter")}>
            Add a chapter
          </Button>
        }
      >
        Plan here in a table, or just start writing and let the outline follow.
      </Empty>
    );
  return (
    <div ref={box} data-outline className="min-h-0 flex-1 overflow-auto">
      <div className="min-w-[900px]">
        <div className={clsx(GRID, "sticky top-0 z-10 h-8 border-b border-line-strong bg-wall px-3 text-sm text-ink-2 [&>span]:px-1.5")}>
          <span>Title</span>
          <span>What happens</span>
          <span>Point of view</span>
          <span>Story date</span>
          <span>Status</span>
          <span>Label</span>
          <span className="text-right">Words</span>
          <span className="text-right">Target</span>
        </div>
        <div style={{ height: v.getTotalSize(), position: "relative" }}>
          <div style={{ transform: `translateY(${v.getVirtualItems()[0]?.start ?? 0}px)` }}>
            {v.getVirtualItems().map((x) => (
              <Row key={x.key} n={rows[x.index]!.n} depth={rows[x.index]!.depth} i={x.index} t={t} />
            ))}
          </div>
        </div>
      </div>
    </div>
  );
}
