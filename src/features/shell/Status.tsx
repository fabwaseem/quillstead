// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { Timer } from "@phosphor-icons/react";
import { useEffect, useState } from "react";
import { openDialog, say, set, useApp } from "@/app/store";
import { Tip } from "@/components/ui/controls";
import { Candle } from "@/components/ui/marks";
import { Menu } from "@/components/ui/overlays";
import { saveAll } from "@/features/editor/desk";
import { useNow } from "@/features/editor/now";
import { nameOf, treeOf } from "@/lib/tree";
import { countWords, num, plural } from "@/lib/words";

const chip = "flex h-[22px] items-center gap-1.5 rounded px-2 hover:bg-hover active:bg-press whitespace-nowrap";

function Picked() {
  const { view, tick } = useNow();
  const [n, setN] = useState(0);
  // biome-ignore lint/correctness/useExhaustiveDependencies: counts again when the caret moves
  useEffect(() => {
    const t = setTimeout(() => {
      if (!view || view.isDestroyed || view.state.selection.empty) return setN(0);
      const { from, to } = view.state.selection;
      setN(countWords(view.state.doc.textBetween(from, to, " ", " ")));
    }, 120);
    return () => clearTimeout(t);
  }, [view, tick]);
  return n ? <span className="text-candle">{plural(n, "word")} selected</span> : null;
}

function Sprint() {
  const sprint = useApp((s) => s.sprint);
  const today = useApp((s) => s.today);
  const [now, setNow] = useState(Date.now());
  useEffect(() => {
    if (!sprint) return;
    const t = setInterval(() => {
      setNow(Date.now());
      if (Date.now() < sprint.until) return;
      set((s) => {
        const w = Math.max(0, s.today.added - sprint.from);
        say({ tone: "good", text: `${sprint.minutes} minutes done: ${plural(w, "new word")}.` });
        return { sprint: null };
      });
    }, 1000);
    return () => clearInterval(t);
  }, [sprint]);
  const start = (minutes: number) => ({
    label: `${minutes} minutes`,
    run: () => set({ sprint: { until: Date.now() + minutes * 60_000, from: today.added, minutes } }),
  });
  if (sprint) {
    const left = Math.max(0, Math.ceil((sprint.until - now) / 1000));
    return (
      <Tip label="Stop the session" side="top">
        <button type="button" className={chip} onClick={() => set({ sprint: null })}>
          <Timer size={15} className="text-candle" />
          <span className="num">
            {Math.floor(left / 60)}:{String(left % 60).padStart(2, "0")}, {plural(Math.max(0, today.added - sprint.from), "word")}
          </span>
        </button>
      </Tip>
    );
  }
  return (
    <Menu side="top" align="end" items={() => [{ head: "Write for" }, start(10), start(20), start(30), start(45), start(60)]}>
      <button type="button" className={chip}>
        <Timer size={15} />
        Session
      </button>
    </Menu>
  );
}

export function Status() {
  const nodes = useApp((s) => s.nodes);
  const here = useApp((s) => s.here);
  const save = useApp((s) => s.save);
  const today = useApp((s) => s.today);
  const goals = useApp((s) => s.goals);
  const view = useApp((s) => s.view);
  const suggest = useApp((s) => s.suggest);
  const t = treeOf(nodes);
  const n = here === null ? undefined : nodes.get(here);
  const net = Math.max(0, today.added);
  const met = goals.daily > 0 && net >= goals.daily;
  return (
    <footer className="tools num flex h-7 shrink-0 items-center gap-1 border-t border-line bg-shelf px-2 text-sm text-ink-2">
      <Tip label={save.state === "failed" ? `${save.why} ${save.hint}` : "Every change goes to the book file within a second"} side="top">
        <button type="button" className={chip} onClick={() => void saveAll()} data-save={save.state}>
          <span
            className={`size-2 rounded-full ${save.state === "failed" ? "bg-russet" : save.state === "waiting" ? "bg-flame" : "bg-moss"}`}
          />
          <span className={save.state === "failed" ? "font-medium text-russet" : ""}>
            {save.state === "failed" ? "Not saved, trying again" : save.state === "waiting" ? "Saving" : "Saved"}
          </span>
        </button>
      </Tip>
      {view === "write" && n && (
        <span className="min-w-0 truncate px-1">
          {nameOf(n, t)}: {plural(n.words, "word")}
          {n.target > 0 && ` of ${num(n.target)}`}
        </span>
      )}
      <Picked />
      {suggest && <span className="rounded-sm bg-candle-soft px-1.5 text-ink">Revision marks on</span>}
      <div className="flex-1" />
      <span className="px-1 whitespace-nowrap">Book: {plural(t.total, "word")}</span>
      <Tip label={goals.daily ? "Goals and deadline" : "Set a goal for the day"} side="top">
        <button type="button" className={chip} onClick={() => openDialog({ type: "goals" })}>
          <Candle part={goals.daily ? net / goals.daily : 0} lit={net > 0} height={18} />
          {goals.daily
            ? met
              ? `${num(net)} today, goal reached`
              : `${num(net)} of ${num(goals.daily)} today`
            : `${plural(net, "word")} today`}
        </button>
      </Tip>
      <Sprint />
    </footer>
  );
}
