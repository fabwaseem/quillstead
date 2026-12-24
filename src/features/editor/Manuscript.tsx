// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { Plus } from "@phosphor-icons/react";
import clsx from "clsx";
import { type CSSProperties, createContext, memo, useContext, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { addNode, changeNode, goTo, joinBefore, onSeek, seeking, splitHere } from "@/app/actions";
import { set, useApp } from "@/app/store";
import { useDraft } from "@/components/ui/controls";
import { Context } from "@/components/ui/overlays";
import { sceneMenu } from "@/features/binder/menu";
import type { Node } from "@/lib/ipc";
import { nameOf, type Tree, treeOf } from "@/lib/tree";
import { allSheets } from "./desk";
import { look } from "./look";
import { getScroller, setScroller, useNow } from "./now";
import { SceneEditor } from "./SceneEditor";

type Watch = { on(el: Element, f: (near: boolean) => void): () => void };
const Near = createContext<Watch | null>(null);

/** Real heights of scenes that were shown, so leaving them does not move the page. */
const heights = new Map<string, number>();

const Slot = memo(function Slot({
  id,
  words,
  label,
  setting,
  wpl,
  line,
}: {
  id: number;
  words: number;
  label: string;
  setting: string;
  wpl: number;
  line: number;
}) {
  const box = useRef<HTMLDivElement>(null);
  const watch = useContext(Near);
  const [near, setNear] = useState(false);
  const [ready, setReady] = useState(false);
  const key = `${id}:${setting}`;
  useEffect(() => (box.current && watch ? watch.on(box.current, setNear) : undefined), [watch]);
  useLayoutEffect(() => {
    const el = box.current;
    if (!near || !ready || !el) return;
    return () => {
      if (el.offsetHeight) heights.set(key, el.offsetHeight);
      setReady(false);
    };
  }, [near, ready, key]);
  const guess = heights.get(key) ?? Math.max(line * 3, Math.round((words / wpl) * line * 1.12));
  return (
    <div ref={box} data-scene={id} style={near && ready ? undefined : { minHeight: guess }}>
      {near && <SceneEditor id={id} label={label} onReady={() => setReady(true)} />}
    </div>
  );
});

function Heading({ node, tree }: { node: Node; tree: Tree }) {
  const n = tree.number(node.id);
  const d = useDraft(node.title, (title) => void changeNode([node.id], { title }));
  const part = node.kind === "part";
  return (
    <div className={clsx("text-center", part ? "pt-24 pb-8" : "pt-16 pb-9")} data-head={node.id}>
      <p className="mb-1 font-serif text-lg text-candle italic">{part ? "Part" : n ? `Chapter ${n}` : "Not numbered"}</p>
      <input
        aria-label={part ? "Part title" : "Chapter title"}
        placeholder={part ? "Name this part" : "Name this chapter"}
        spellCheck={false}
        {...d}
        onKeyDown={(e) => {
          if (e.key !== "Enter") return;
          e.currentTarget.blur();
          const first = tree.under(node.id).find((x) => x.kind === "scene");
          if (first) goTo(first.id, "start");
        }}
        className={clsx(
          "w-full rounded bg-transparent text-center font-serif leading-tight font-medium placeholder:text-ink-2/60 hover:bg-raised focus-visible:bg-raised",
          part ? "text-[34px]" : "text-2xl",
        )}
      />
    </div>
  );
}

const FONTS: Record<string, string> = {
  Alegreya: '"Alegreya Variable", serif',
  "EB Garamond": '"EB Garamond", serif',
  "Crimson Pro": '"Crimson Pro", serif',
  "Libre Baskerville": '"Libre Baskerville", serif',
  "Cormorant Garamond": '"Cormorant Garamond", serif',
  "Alegreya Sans": '"Alegreya Sans", sans-serif',
  "Courier New": '"Courier New", monospace',
};
export const FONT_NAMES = Object.keys(FONTS);

type Row = { head: Node } | { scene: Node; first: boolean };

function rowsFor(tree: Tree, nodes: Map<number, Node>, here: number | null, scope: string): Row[] {
  const n = here === null ? undefined : nodes.get(here);
  if (n && (n.section !== "body" || scope === "scene")) return [{ scene: n, first: true }];
  const chapter = n ? tree.chapterOf(n.id) : undefined;
  if (scope === "scene" || (scope === "chapter" && !chapter)) return n ? [{ scene: n, first: true }] : [];
  const roots = scope === "chapter" && chapter ? [chapter] : tree.kids(null, "body");
  const rows: Row[] = [];
  const walk = (x: Node) => {
    if (x.kind === "scene" || x.kind === "page") rows.push({ scene: x, first: !rows.length || "head" in rows.at(-1)! });
    else rows.push({ head: x });
    for (const k of tree.kids(x.id, "body")) walk(k);
  };
  for (const r of roots) walk(r);
  return rows;
}

export function Manuscript() {
  const nodes = useApp((s) => s.nodes);
  const here = useApp((s) => s.here);
  const scope = useApp((s) => s.scope);
  const p = useApp((s) => s.prefs);
  const box = useRef<HTMLDivElement>(null);
  const [watch, setWatch] = useState<Watch | null>(null);
  const tree = treeOf(nodes);
  // In one long text the caret's scene does not change what is shown.
  const anchor = scope === "all" && (here === null || nodes.get(here)?.section === "body") ? null : here;
  const rows = useMemo(() => rowsFor(tree, nodes, anchor, scope), [tree, nodes, anchor, scope]);

  useLayoutEffect(() => {
    const root = box.current;
    if (!root) return;
    setScroller(root);
    const by = new Map<Element, (near: boolean) => void>();
    const io = new IntersectionObserver((es) => es.forEach((e) => void by.get(e.target)?.(e.isIntersecting)), {
      root,
      rootMargin: "1200px 0px",
    });
    setWatch({
      on(el, f) {
        by.set(el, f);
        io.observe(el);
        return () => {
          by.delete(el);
          io.unobserve(el);
        };
      },
    });
    let t = 0;
    const onScroll = () => {
      clearTimeout(t);
      t = window.setTimeout(() => {
        for (const s of allSheets()) if (s.view) void look(s.view);
      }, 180);
    };
    root.addEventListener("scroll", onScroll, { passive: true });
    return () => {
      io.disconnect();
      clearTimeout(t);
      root.removeEventListener("scroll", onScroll);
      setScroller(null);
    };
  }, []);

  // biome-ignore lint/correctness/useExhaustiveDependencies: only a new scope moves the page by itself
  useEffect(() => {
    const bring = (id: number | null) => {
      const el = id === null ? null : box.current?.querySelector<HTMLElement>(`[data-scene="${id}"]`);
      const root = getScroller();
      if (!el || !root) return;
      const head = el.previousElementSibling as HTMLElement | null;
      const at = head && "head" in head.dataset ? head : el;
      root.scrollTop += at.getBoundingClientRect().top - root.getBoundingClientRect().top - 24;
    };
    bring(seeking() ?? here);
    return onSeek(() => {
      const id = seeking();
      // Once the list of scenes has followed the new place.
      setTimeout(() => bring(id), 0);
    });
  }, [scope]);

  const wpl = Math.max(4, p.measure / 5.9);
  const line = p.size * p.lead;
  const setting = `${p.font}/${p.size}/${p.lead}/${p.measure}/${p.indent}`;
  const style = {
    "--ms-font": FONTS[p.font] ?? FONTS.Alegreya,
    "--ms-size": `${p.size}px`,
    "--ms-lead": p.lead,
    maxWidth: `calc(${Math.round(p.measure * p.size * 0.445)}px + 8rem)`,
  } as CSSProperties;

  return (
    <div
      ref={box}
      data-manuscript
      className={clsx("h-full overflow-y-auto overflow-x-hidden px-6", p.focusPara && "one-paragraph")}
      onMouseDown={(e) => {
        // A click on the blank foot of the page puts the caret at the end of the text.
        if (e.target instanceof HTMLElement && e.target.dataset.foot) {
          e.preventDefault();
          const last = [...rows].reverse().find((r) => "scene" in r);
          if (last && "scene" in last) goTo(last.scene.id, "end");
        }
      }}
    >
      <article
        style={style}
        className={clsx("mx-auto my-6 min-h-[calc(100%-3rem)] bg-page px-16 pt-14 shadow-page", p.indent ? "indented" : "spaced")}
        aria-label="Manuscript"
      >
        <Near.Provider value={watch}>
          {rows.map((r) =>
            "head" in r ? (
              <Heading key={r.head.id} node={r.head} tree={tree} />
            ) : (
              <SceneRow key={r.scene.id} node={r.scene} first={r.first} tree={tree} solo={rows.length === 1}>
                <div className="sheet">
                  <Slot id={r.scene.id} words={r.scene.words} label={nameOf(r.scene, tree)} setting={setting} wpl={wpl} line={line} />
                </div>
              </SceneRow>
            ),
          )}
        </Near.Provider>
        <div className="tools flex justify-center gap-1 pt-10 text-ink-2">
          {rows.length > 0 && scope !== "scene" && (
            <>
              <Quiet onClick={() => void addNode("scene", { after: lastScene(rows) })}>New scene</Quiet>
              <Quiet onClick={() => void addNode("chapter", { after: lastScene(rows) })}>New chapter</Quiet>
            </>
          )}
        </div>
        <div data-foot="1" className="h-[42vh]" />
      </article>
    </div>
  );
}
const lastScene = (rows: Row[]) => {
  const r = rows.at(-1);
  return r ? ("scene" in r ? r.scene.id : r.head.id) : undefined;
};
const Quiet = ({ children, onClick }: { children: string; onClick: () => void }) => (
  <button
    type="button"
    onClick={onClick}
    className="inline-flex h-7 items-center gap-1.5 rounded px-2.5 transition-colors hover:bg-raised hover:text-ink active:bg-press"
  >
    <Plus size={14} />
    {children}
  </button>
);

function SceneRow({
  node,
  first,
  tree,
  solo,
  children,
}: {
  node: Node;
  first: boolean;
  tree: Tree;
  solo: boolean;
  children: React.ReactNode;
}) {
  const on = useNow((s) => s.id === node.id);
  return (
    <>
      {(!first || solo) && (
        <Context
          items={() => sceneMenu(node, { split: () => void splitHere(), join: joinBefore })}
          render={
            <button
              type="button"
              onClick={() => {
                goTo(node.id);
                set({ panel: "notes" });
              }}
              className={clsx(
                "tools mx-auto block max-w-full truncate rounded px-3 font-sans text-sm hover:bg-raised",
                solo ? "mb-6 h-7" : "my-5 h-7",
                on ? "text-candle" : "text-ink-2",
              )}
            />
          }
        >
          {nameOf(node, tree)}
        </Context>
      )}
      {children}
    </>
  );
}
