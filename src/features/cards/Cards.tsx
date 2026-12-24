// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { Plus } from "@phosphor-icons/react";
import clsx from "clsx";
import { memo, type PointerEvent, useEffect, useRef, useState } from "react";
import * as a from "@/app/actions";
import { get, set, useApp } from "@/app/store";
import { Button, colorVar, Empty, useDraft } from "@/components/ui/controls";
import { Context } from "@/components/ui/overlays";
import { StatusDot } from "@/features/binder/Binder";
import { sceneMenu } from "@/features/binder/menu";
import type { Node } from "@/lib/ipc";
import { mod } from "@/lib/system";
import { nameOf, treeOf } from "@/lib/tree";
import { num, plural } from "@/lib/words";
import { labelOf } from "./shared";

interface Spot {
  parent: number;
  at: number;
}

const Card = memo(function Card({
  node,
  on,
  name,
  pov,
  onDown,
  mark,
}: {
  node: Node;
  on: boolean;
  name: string;
  pov?: { name: string; color: string };
  onDown: (e: PointerEvent, id: number) => void;
  mark: "before" | "after" | null;
}) {
  const title = useDraft(node.title, (title) => void a.changeNode([node.id], { title }));
  const syn = useDraft(node.synopsis, (synopsis) => void a.changeNode([node.id], { synopsis }));
  const [, label, tint] = labelOf(node.label);
  return (
    <Context
      items={() => sceneMenu(node)}
      render={
        <article
          data-card={node.id}
          aria-label={name}
          onPointerDown={(e) => onDown(e, node.id)}
          onClick={(e) =>
            set((s) => ({
              here: node.id,
              sel: mod(e) ? (s.sel.includes(node.id) ? s.sel.filter((x) => x !== node.id) : [...s.sel, node.id]) : [node.id],
            }))
          }
          onDoubleClick={(e) => (e.target as HTMLElement).tagName !== "TEXTAREA" && a.goTo(node.id, "start")}
          className={clsx(
            "relative flex h-[158px] cursor-grab flex-col border bg-page shadow-[0_1px_2px_rgb(60_48_20/0.16)] active:cursor-grabbing",
            on ? "border-moss outline-1 outline-moss" : "border-line hover:border-line-strong",
            !node.include && "opacity-60",
          )}
        />
      }
    >
      {/* An index card: red rule under the title, as they are printed. */}
      <div className="flex h-8 shrink-0 items-center gap-1.5 border-b border-russet/45 pr-2.5 pl-2.5">
        <input
          {...title}
          aria-label="Scene title"
          placeholder={name}
          spellCheck={false}
          onKeyDown={(e) => e.key === "Enter" && e.currentTarget.blur()}
          className="h-6 min-w-0 flex-1 truncate rounded bg-transparent font-serif text-[15.5px] font-medium placeholder:text-ink-2 focus-visible:bg-raised"
        />
        <span className="text-moss">
          <StatusDot status={node.status} />
        </span>
      </div>
      <textarea
        {...syn}
        aria-label="What happens"
        placeholder="What happens here?"
        className="min-h-0 flex-1 resize-none bg-transparent px-2.5 py-1.5 leading-[19px] focus-visible:bg-raised"
      />
      <footer className="num flex h-7 shrink-0 items-center gap-2 px-2.5 text-sm text-ink-2">
        {node.label && (
          <span className="flex min-w-0 items-center gap-1.5 truncate">
            <span className="h-3 w-1.5 shrink-0" style={{ background: colorVar(tint) }} />
            <span className="truncate">{label}</span>
          </span>
        )}
        <span className="min-w-0 flex-1 truncate">{pov?.name.split(" ")[0]}</span>
        <span>{num(node.words)}</span>
      </footer>
      {mark && <span className={clsx("absolute inset-y-0 w-1 rounded bg-flame", mark === "before" ? "-left-2" : "-right-2")} />}
    </Context>
  );
});

export function Cards() {
  const nodes = useApp((s) => s.nodes);
  const sel = useApp((s) => s.sel);
  const cast = useApp((s) => s.cast);
  const t = treeOf(nodes);
  const box = useRef<HTMLDivElement>(null);
  const [spot, setSpot] = useState<Spot | null>(null);
  const [ghost, setGhost] = useState<{ x: number; y: number; text: string } | null>(null);
  const people = new Map(cast.map((e) => [e.id, e]));

  useEffect(() => {
    const id = get().here;
    if (id !== null) box.current?.querySelector(`[data-card="${id}"]`)?.scrollIntoView({ block: "center" });
  }, []);

  const down = (e: PointerEvent, id: number) => {
    if (e.button !== 0) return;
    const from = { x: e.clientX, y: e.clientY };
    let on = false;
    let ids: number[] = [];
    let scroll = 0;
    // Kept here as well: the button can come up before the screen has caught up.
    let target: Spot | null = null;
    const find = (m: globalThis.PointerEvent): Spot | null => {
      const el = document.elementFromPoint(m.clientX, m.clientY);
      const row = el?.closest<HTMLElement>("[data-chapter]");
      if (!row) return null;
      const parent = Number(row.dataset.chapter);
      const cards = [...row.querySelectorAll<HTMLElement>("[data-card]")];
      let at = cards.length;
      for (let i = 0; i < cards.length; i++) {
        const b = cards[i]!.getBoundingClientRect();
        if (m.clientY < b.bottom + 6 && m.clientX < b.left + b.width / 2) {
          at = i;
          break;
        }
        if (m.clientY < b.top) {
          at = i;
          break;
        }
      }
      return { parent, at };
    };
    const move = (m: globalThis.PointerEvent) => {
      if (!on) {
        if (Math.hypot(m.clientX - from.x, m.clientY - from.y) < 6) return;
        on = true;
        (document.activeElement as HTMLElement | null)?.blur();
        const chosen = get().sel.includes(id) ? get().sel : [id];
        ids = treeOf(get().nodes)
          .scenes.filter((n) => chosen.includes(n.id))
          .map((n) => n.id);
        document.body.style.cursor = "grabbing";
      }
      m.preventDefault();
      getSelection()?.removeAllRanges();
      const n = get().nodes.get(id);
      setGhost({ x: m.clientX, y: m.clientY, text: ids.length > 1 ? `${ids.length} scenes` : n ? nameOf(n) : "" });
      target = find(m);
      setSpot(target);
      const b = box.current?.getBoundingClientRect();
      scroll = b ? (m.clientY < b.top + 40 ? -12 : m.clientY > b.bottom - 40 ? 12 : 0) : 0;
    };
    const tick = setInterval(() => scroll && box.current?.scrollBy(0, scroll), 16);
    const end = (go: boolean) => {
      clearInterval(tick);
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      window.removeEventListener("keydown", esc, true);
      document.body.style.cursor = "";
      const s = target;
      setGhost(null);
      setSpot(null);
      if (on && go && s) void a.moveNodes(ids, s.parent, s.at);
    };
    const up = () => end(true);
    const esc = (k: KeyboardEvent) => k.key === "Escape" && end(false);
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
    window.addEventListener("keydown", esc, true);
  };

  const chapters = t
    .kids(null)
    .flatMap((n) => (n.kind === "part" ? t.kids(n.id).map((c, i) => ({ c, part: i ? null : n })) : [{ c: n, part: null }]));
  if (!chapters.length)
    return (
      <Empty
        title="Nothing on the board yet"
        action={
          <Button tone="main" onClick={() => void a.addNode("chapter")}>
            Add a chapter
          </Button>
        }
      >
        Every scene gets a card here. Move the cards until the story holds.
      </Empty>
    );
  return (
    <div ref={box} data-cards className="min-h-0 flex-1 overflow-y-auto px-6 pb-16">
      {chapters.map(({ c, part }) => {
        const scenes = t.kids(c.id);
        return (
          <section key={c.id} data-chapter={c.id} className="pt-5 [contain-intrinsic-size:auto_260px] [content-visibility:auto]">
            {part && <h2 className="mb-3 border-b border-line pt-3 pb-1 font-serif text-xl text-candle italic">{nameOf(part, t)}</h2>}
            <header className="mb-2 flex items-baseline gap-3">
              <h3 className="min-w-0 truncate font-serif text-lg font-medium">
                {t.number(c.id) && c.title ? `${t.number(c.id)}. ` : ""}
                {nameOf(c, t)}
              </h3>
              <span className="num text-sm whitespace-nowrap text-ink-2">
                {plural(scenes.length, "scene")}, {plural(t.words(c.id), "word")}
              </span>
            </header>
            <div className="grid grid-cols-[repeat(auto-fill,minmax(212px,1fr))] gap-x-4 gap-y-4">
              {scenes.map((n, i) => {
                const p = n.pov === null ? undefined : people.get(n.pov);
                const mark =
                  spot?.parent === c.id
                    ? spot.at === i
                      ? "before"
                      : spot.at === scenes.length && i === scenes.length - 1
                        ? "after"
                        : null
                    : null;
                return <Card key={n.id} node={n} on={sel.includes(n.id)} name={nameOf(n, t)} pov={p} onDown={down} mark={mark} />;
              })}
              <button
                type="button"
                onClick={() => void a.addNode("scene", { into: c.id })}
                aria-label={`Add a scene to ${nameOf(c, t)}`}
                className={clsx(
                  "flex h-[158px] items-center justify-center gap-1.5 border border-dashed text-ink-2 transition-colors hover:border-line-strong hover:bg-raised hover:text-ink",
                  spot?.parent === c.id && !scenes.length ? "border-flame bg-candle-soft" : "border-line",
                )}
              >
                <Plus size={16} />
                Scene
              </button>
            </div>
          </section>
        );
      })}
      {ghost && (
        <div
          className="pointer-events-none fixed z-50 w-44 truncate border border-line bg-page px-3 py-2 font-serif shadow-float"
          style={{ left: ghost.x + 10, top: ghost.y + 10 }}
        >
          {ghost.text}
        </div>
      )}
    </div>
  );
}
