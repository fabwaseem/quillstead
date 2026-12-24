// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { MagnifyingGlass } from "@phosphor-icons/react";
import clsx from "clsx";
import { useEffect, useMemo, useRef, useState } from "react";
import { goTo } from "@/app/actions";
import { COMMANDS } from "@/app/commands";
import { set, useApp } from "@/app/store";
import { Dialog } from "@/components/ui/overlays";
import { keyText } from "@/lib/system";
import { nameOf, treeOf } from "@/lib/tree";

interface Item {
  key: string;
  label: string;
  side: string;
  run: () => void;
}
/** All words of the query must appear; earlier and tighter matches come first. */
function score(label: string, q: string): number {
  const l = label.toLowerCase();
  let s = 0;
  for (const w of q.toLowerCase().split(/\s+/).filter(Boolean)) {
    const i = l.indexOf(w);
    if (i < 0) return -1;
    s += i === 0 ? 0 : /\s/.test(l[i - 1]!) ? 1 : 4;
  }
  return s;
}

export function Palette() {
  const open = useApp((s) => s.palette);
  return open ? <Box /> : null;
}
function Box() {
  const nodes = useApp((s) => s.nodes);
  const cast = useApp((s) => s.cast);
  const has = useApp((s) => !!s.project);
  const [q, setQ] = useState("");
  const [at, setAt] = useState(0);
  const list = useRef<HTMLDivElement>(null);
  const items = useMemo(() => {
    const t = treeOf(nodes);
    const all: Item[] = [
      ...COMMANDS.filter((c) => c.id !== "palette" && (has || c.always)).map((c) => ({
        key: c.id,
        label: c.label,
        side: c.keys ?? "",
        run: c.run,
      })),
      ...(q.trim()
        ? [
            ...[...nodes.values()]
              .filter((n) => n.trashed === null && n.kind !== "folder")
              .map((n) => {
                const c = n.kind === "scene" ? t.chapterOf(n.id) : undefined;
                return { key: `n${n.id}`, label: nameOf(n, t), side: c ? nameOf(c, t) : n.kind, run: () => goTo(n.id, "start") };
              }),
            ...cast.map((e) => ({ key: `e${e.id}`, label: e.name, side: e.kind, run: () => set({ view: "cast", castOpen: e.id }) })),
          ]
        : []),
    ];
    return all
      .map((i) => ({ i, s: score(i.label, q) }))
      .filter((x) => x.s >= 0)
      .sort((a, b) => a.s - b.s)
      .slice(0, 60)
      .map((x) => x.i);
  }, [q, nodes, cast, has]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: keep the chosen line in sight
  useEffect(() => {
    list.current?.querySelector("[aria-selected=true]")?.scrollIntoView({ block: "nearest" });
  }, [at, items]);
  const go = (i: Item | undefined) => {
    if (!i) return;
    set({ palette: false });
    setTimeout(i.run, 0);
  };
  return (
    <Dialog bare title="Search commands and scenes" width={560} onClose={() => set({ palette: false })}>
      <div className="flex h-12 items-center gap-2.5 border-b border-line px-4">
        <MagnifyingGlass size={17} className="text-ink-2" />
        <input
          data-first
          role="combobox"
          aria-expanded="true"
          aria-controls="palette-list"
          aria-label="Search"
          value={q}
          placeholder={has ? "A command, scene or character" : "A command"}
          spellCheck={false}
          onChange={(e) => {
            setQ(e.target.value);
            setAt(0);
          }}
          onKeyDown={(e) => {
            if (e.key === "ArrowDown" || e.key === "ArrowUp") {
              e.preventDefault();
              setAt((i) => (items.length ? (i + (e.key === "ArrowDown" ? 1 : -1) + items.length) % items.length : 0));
            } else if (e.key === "Enter") {
              e.preventDefault();
              go(items[at]);
            }
          }}
          className="h-full flex-1 bg-transparent text-base outline-none"
        />
      </div>
      <div ref={list} id="palette-list" role="listbox" aria-label="Results" className="max-h-[380px] overflow-y-auto p-1.5">
        {items.map((i, k) => (
          <button
            key={i.key}
            type="button"
            role="option"
            aria-selected={k === at}
            tabIndex={-1}
            onPointerMove={() => setAt(k)}
            onClick={() => go(i)}
            className={clsx("flex h-8 w-full items-center gap-4 rounded px-2.5 text-left", k === at && "bg-moss text-on-moss")}
          >
            <span className="min-w-0 flex-1 truncate">{i.label}</span>
            <span className="num max-w-52 truncate text-sm opacity-75">{i.side}</span>
          </button>
        ))}
        {!items.length && (
          <p className="px-3 py-6 text-center text-ink-2">
            Nothing by that name. To search the text itself, use Find in the book, {keyText("Ctrl+F")}.
          </p>
        )}
      </div>
    </Dialog>
  );
}
