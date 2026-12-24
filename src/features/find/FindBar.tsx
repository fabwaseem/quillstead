// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { X } from "@phosphor-icons/react";
import { useVirtualizer } from "@tanstack/react-virtual";
import clsx from "clsx";
import { useEffect, useMemo, useRef, useState } from "react";
import { goTo, reload, saveAll, select } from "@/app/actions";
import { apply, attempt, get, say, set, useApp } from "@/app/store";
import { Button, IconButton } from "@/components/ui/controls";
import { allSheets } from "@/features/editor/desk";
import { useNow } from "@/features/editor/now";
import { paint } from "@/features/editor/paint";
import { type Hit, ipc } from "@/lib/ipc";
import { keyText } from "@/lib/system";
import { nameOf, treeOf } from "@/lib/tree";
import { num, plural } from "@/lib/words";
import { placesIn } from "./hits";

export function FindBar() {
  const [text, setText] = useState(() => {
    const v = useNow.getState().view;
    if (!v || v.isDestroyed || v.state.selection.empty) return "";
    const t = v.state.doc.textBetween(v.state.selection.from, v.state.selection.to, "\n");
    return t.length < 80 && !t.includes("\n") ? t : "";
  });
  const [put, setPut] = useState("");
  const [matchCase, setCase] = useState(false);
  const [wholeWord, setWhole] = useState(false);
  const [hits, setHits] = useState<Hit[] | null>(null);
  const [at, setAt] = useState(-1);
  const [busy, setBusy] = useState(false);
  const nodes = useApp((s) => s.nodes);
  const rest = useNow((s) => s.rest);
  const q = useMemo(() => ({ text, matchCase, wholeWord }), [text, matchCase, wholeWord]);
  const t = treeOf(nodes);
  const box = useRef<HTMLDivElement>(null);
  const v = useVirtualizer({ count: hits?.length ?? 0, getScrollElement: () => box.current, estimateSize: () => 26, overscan: 10 });

  // biome-ignore lint/correctness/useExhaustiveDependencies: searches again after the text changed
  useEffect(() => {
    if (!text.trim()) {
      setHits(null);
      return;
    }
    let old = false;
    const go = setTimeout(async () => {
      await saveAll();
      const h = await attempt(ipc.findAll(q));
      if (!old && h) setHits(h);
    }, 180);
    return () => {
      old = true;
      clearTimeout(go);
    };
  }, [q, rest]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: paints again as scenes come into view
  useEffect(() => {
    const mark = () => {
      for (const s of allSheets())
        if (s.view)
          paint(
            s.view,
            "find",
            placesIn(s.view.state.doc, q).map(([from, to]) => ({ from, to, class: "p-find" })),
          );
    };
    mark();
    const later = setInterval(mark, 700);
    return () => clearInterval(later);
  }, [q, rest]);
  useEffect(
    () => () => {
      for (const s of allSheets()) if (s.view) paint(s.view, "find", []);
    },
    [],
  );

  const open = (i: number, focus = true) => {
    const h = hits?.[i];
    if (!h) return;
    setAt(i);
    v.scrollToIndex(i, { align: "auto" });
    goTo(h.node, null, (view) => {
      const p = placesIn(view.state.doc, q)[h.nth];
      if (p) select(view, p[0], p[1]);
      if (!focus) document.querySelector<HTMLInputElement>("[data-find]")?.focus();
    });
  };
  const move = (d: number) => {
    if (hits?.length) open((at + d + hits.length) % hits.length, false);
  };
  const close = () => {
    set({ find: false });
    useNow.getState().view?.focus();
  };
  const replace = async (only: [number, number][] | null) => {
    if (!(await saveAll())) return;
    setBusy(true);
    const r = await attempt(ipc.replaceAll(q, put, only));
    setBusy(false);
    if (!r) return;
    apply(r.patch);
    await attempt(reload(r.patch.docs));
    useNow.setState((s) => ({ rest: s.rest + 1 }));
    if (!only)
      say({
        tone: "good",
        text: `Replaced ${plural(r.count, "match", "matches")} in ${plural(r.scenes, "scene")}. Undo it with ${keyText("Ctrl+Alt+Z")}.`,
      });
  };
  const box2 = (on: boolean, f: (b: boolean) => void, label: string, short: string) => (
    <button
      type="button"
      aria-pressed={on}
      title={label}
      aria-label={label}
      onClick={() => f(!on)}
      className={clsx("h-[30px] rounded px-2 text-sm", on ? "bg-moss-soft" : "text-ink-2 hover:bg-hover")}
    >
      {short}
    </button>
  );
  return (
    <section
      aria-label="Find in the book"
      className="shrink-0 border-b border-line bg-raised"
      onKeyDown={(e) => {
        if (e.key === "Escape") {
          e.stopPropagation();
          close();
        }
      }}
    >
      <div className="flex flex-wrap items-center gap-2 px-3 py-2">
        <input
          data-find
          // biome-ignore lint/a11y/noAutofocus: opened by the writer to type in
          autoFocus
          value={text}
          onChange={(e) => {
            setText(e.target.value);
            setAt(-1);
          }}
          onKeyDown={(e) => {
            if (e.key !== "Enter") return;
            e.preventDefault();
            move(e.shiftKey ? -1 : 1);
          }}
          placeholder="Find in the book"
          aria-label="Find"
          spellCheck={false}
          className="field w-56! shrink"
        />
        {box2(matchCase, setCase, "Match capitals", "Aa")}
        {box2(wholeWord, setWhole, "Find the whole word only", "Whole word")}
        <input
          value={put}
          onChange={(e) => setPut(e.target.value)}
          placeholder="Replace with"
          aria-label="Replace with"
          spellCheck={false}
          className="field w-48! shrink"
        />
        <Button
          disabled={at < 0 || !hits?.[at] || busy}
          onClick={() => {
            const h = hits?.[at];
            if (h) void replace([[h.node, h.nth]]).then(() => setAt((i) => i - 1));
          }}
        >
          Replace
        </Button>
        <Button disabled={!hits?.length} busy={busy} onClick={() => void replace(null)}>
          Replace all
        </Button>
        <span role="status" className="num shrink-0 grow text-sm text-ink-2">
          {hits &&
            (hits.length
              ? `${at >= 0 ? `${num(at + 1)} of ` : ""}${hits.length >= 5000 ? "the first 5,000" : plural(hits.length, "match", "matches")}`
              : "Nothing found")}
        </span>
        <IconButton icon={X} label="Close" keys="Esc" onClick={close} />
      </div>
      {!!hits?.length && (
        <div ref={box} className="max-h-40 overflow-y-auto border-t border-line px-2 py-1">
          <div style={{ height: v.getTotalSize(), position: "relative" }}>
            {v.getVirtualItems().map((x) => {
              const h = hits[x.index]!;
              const n = get().nodes.get(h.node);
              return (
                <button
                  key={x.key}
                  type="button"
                  onClick={() => open(x.index)}
                  style={{ transform: `translateY(${x.start}px)` }}
                  className={clsx(
                    "absolute inset-x-0 top-0 flex h-[26px] items-center gap-3 rounded px-2 text-left",
                    x.index === at ? "bg-moss-soft" : "hover:bg-hover",
                  )}
                >
                  <span className="w-40 shrink-0 truncate text-sm text-ink-2">{n ? nameOf(n, t) : ""}</span>
                  <span className="flex min-w-0 flex-1 font-serif">
                    <span className="w-[38%] shrink-0 truncate text-right [direction:rtl]">
                      <bdi>{h.before.trimEnd()}</bdi>
                    </span>
                    <mark className={clsx("shrink-0 whitespace-pre bg-(--flame)/40 text-ink", /\s$/.test(h.before) && "ml-[0.24em]")}>
                      {h.hit}
                    </mark>
                    <span className="truncate whitespace-pre">{h.after}</span>
                  </span>
                </button>
              );
            })}
          </div>
        </div>
      )}
    </section>
  );
}
