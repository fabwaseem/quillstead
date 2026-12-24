// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { ArrowRight, ArrowsClockwise, Check, CircleNotch, DotsThree } from "@phosphor-icons/react";
import clsx from "clsx";
import { type KeyboardEvent, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { goTo, linePos, saveAll, select } from "@/app/actions";
import { attempt, fail, get, say, set, useApp } from "@/app/store";
import { Button, colorVar, Empty, IconButton, Segments } from "@/components/ui/controls";
import { Menu } from "@/components/ui/overlays";
import { saveEntity } from "@/features/cast/Cast";
import { type ContinuitySlip, ipc, type Known, type Place, type Reading } from "@/lib/ipc";
import { nameOf, treeOf } from "@/lib/tree";
import { num, plural } from "@/lib/words";
import { Names } from "./Names";

const GROUPS: [string, ContinuitySlip["kind"][]][] = [
  ["People", ["death", "looks", "body", "age", "family"]],
  ["Dates", ["date"]],
  ["Names", ["name"]],
  ["Left hanging", ["thread", "person"]],
  ["Spelling", ["spelling"]],
];

/** Kept while the program runs, so that coming back from a scene finds the list where it was. */
let kept: { turn: number; reading: Reading; at: string | null; tab: "slips" | "known" } | null = null;

export function toPlace(p: Place) {
  goTo(p.node, p.len ? null : "end", (v) => {
    if (!p.len) return;
    const a = linePos(v, p.line, p.at);
    const b = linePos(v, p.line, p.at + p.len);
    if (a !== null && b !== null) select(v, a, b);
  });
}

function useWhere() {
  const nodes = useApp((s) => s.nodes);
  return useMemo(() => {
    const t = treeOf(nodes);
    const order = new Map(t.scenes.filter((n) => n.include).map((n, i) => [n.id, i]));
    return {
      part: (id: number) => ((order.get(id) ?? 0) + 0.5) / Math.max(1, order.size),
      chapter: (id: number) => {
        const c = t.chapterOf(id);
        return c ? nameOf(c, t) : "";
      },
      scene: (id: number) => {
        const n = nodes.get(id);
        return n ? nameOf(n, t) : "A scene that is gone";
      },
      ticks: t.scenes.length,
    };
  }, [nodes]);
}

const LETTERS = "ABCDEFGHIJ";

/** The book from the side, with a ribbon at every place the slip is about. */
function Block({ places }: { places: Place[] }) {
  const where = useWhere();
  const spots = places.map((p) => where.part(p.node) * 100);
  return (
    <div className="relative mt-5 mb-1 h-9" aria-hidden="true" data-keep-colour>
      <div className="absolute inset-x-0 bottom-0 h-3.5 border-x-4 border-cloth bg-[repeating-linear-gradient(90deg,var(--leaf-a)_0_3px,var(--leaf-b)_3px_4px)]" />
      {spots.map((x, i) => {
        // Two in one chapter would print over each other.
        const near = spots.slice(0, i).filter((y) => Math.abs(y - x) < 2.5).length;
        return (
          <span key={i} className="absolute bottom-0 flex flex-col items-center" style={{ left: `calc(${x}% + ${near * 16 - 7}px)` }}>
            <span className="num text-sm leading-5 font-medium text-candle">{LETTERS[i]}</span>
            <span className="h-3.5 w-1 bg-flame" />
          </span>
        );
      })}
    </div>
  );
}

function Strip({ p, letter, keyed }: { p: Place; letter?: string; keyed?: boolean }) {
  const where = useWhere();
  const chapter = where.chapter(p.node);
  return (
    <button
      type="button"
      data-strip={keyed || undefined}
      onClick={() => toPlace(p)}
      className="group flex w-full items-start gap-4 border border-line bg-page py-3 pr-3 pl-4 text-left transition-colors hover:border-line-strong"
    >
      {letter && <span className="num w-3 shrink-0 pt-1 font-medium text-candle">{letter}</span>}
      <span className="min-w-0 flex-1">
        <span className="block truncate text-sm text-ink-2">
          {chapter && `${chapter}, `}
          {where.scene(p.node)}
        </span>
        {p.hit ? (
          <span className="mt-0.5 block font-serif text-lg leading-7 [overflow-wrap:anywhere]">
            {p.before}
            <mark className="bg-candle-soft text-ink underline decoration-candle decoration-2 underline-offset-4">{p.hit}</mark>
            {p.after}
          </span>
        ) : (
          <span className="mt-0.5 block font-serif text-lg leading-7">The last scene it is in.</span>
        )}
      </span>
      <span className="mt-1 flex shrink-0 items-center gap-1 text-sm text-ink-2 group-hover:text-moss">
        Go there
        <ArrowRight size={14} />
      </span>
    </button>
  );
}

function Detail({ s, onSettle, again }: { s: ContinuitySlip; onSettle: (s: ContinuitySlip) => void; again: () => void }) {
  const cast = useApp((x) => x.cast);
  const topic = /:(eyes|hair):/.exec(s.key)?.[1];
  const person = cast.find((e) => e.id === s.who);
  const noted = s.title.includes("in your notes");
  // The words the book uses, to choose the right one from.
  const values = topic ? (s.key.split(":").at(-1) ?? "").split(",") : [];
  const decide = async (value: string) => {
    if (!person || !topic) return;
    const label = topic === "eyes" ? "Eyes" : "Hair";
    const has = person.fields.some((f) => f[0].trim().toLowerCase() === topic);
    const fields: [string, string][] = has
      ? person.fields.map((f) => (f[0].trim().toLowerCase() === topic ? [f[0], value] : f))
      : [...person.fields, [label, value]];
    await saveEntity({ ...person, fields });
    say({
      tone: "good",
      text: `${person.name}: ${topic} ${value}, noted in Cast.`,
      hint: "What is left in the list are the places to change.",
    });
    again();
  };
  return (
    <article className="mx-auto flex w-full max-w-3xl flex-col px-8 pt-7 pb-10" aria-label={s.title}>
      <h2 className="font-serif text-2xl leading-8 font-medium text-balance">{s.title}</h2>
      <p className="mt-1 text-ink-2">
        {s.why}
        {s.guessed && " Nobody is named in one of these places, only “he” or “she”, so check who is meant."}
      </p>
      <Block places={s.places} />
      <div className="mt-3 flex flex-col gap-2">
        {s.places.map((p, i) => (
          <Strip key={`${p.node}:${p.line}:${p.at}`} p={p} letter={LETTERS[i]} keyed />
        ))}
      </div>
      <div className="mt-5 flex flex-wrap items-center gap-2">
        {values.length > 0 && person && (
          <>
            {!noted && <span className="mr-1">Which is right?</span>}
            {values.map((v) => (
              <Button key={v} onClick={() => void decide(v)}>
                {noted ? `Change the note to ${v}` : v[0]!.toUpperCase() + v.slice(1)}
              </Button>
            ))}
            <span className="mx-1 h-5 w-px bg-line-strong/50" />
          </>
        )}
        <Button tone={values.length ? "quiet" : "plain"} icon={s.settled ? undefined : Check} onClick={() => onSettle(s)}>
          {s.settled ? "Put back in the list" : "This is meant"}
        </Button>
        {person && (
          <Button tone="quiet" onClick={() => set({ view: "cast", castOpen: person.id })}>
            Open {person.name.length > 24 ? "in Cast" : person.name}
          </Button>
        )}
      </div>
    </article>
  );
}

const TOPICS: Record<string, string> = { eyes: "Eyes", hair: "Hair", age: "Age", family: "Family", death: "Death", wound: "Wounds" };

function Ledger({ known }: { known: Known[] }) {
  const cast = useApp((s) => s.cast);
  const people = cast.filter((e) => known.some((k) => k.who === e.id));
  const [id, setId] = useState<number | null>(null);
  const e = people.find((p) => p.id === id) ?? people[0];
  if (!e)
    return (
      <div className="grid flex-1 place-items-center">
        <Empty title="Nothing noted yet">
          When the text says what somebody looks like, how old they are or who they belong to, it is collected here with the sentence that
          says so.
        </Empty>
      </div>
    );
  const mine = known.filter((k) => k.who === e.id);
  const topics = [...new Set(mine.map((k) => k.topic))];
  return (
    <div className="flex min-h-0 flex-1">
      <nav aria-label="People" className="w-64 shrink-0 overflow-y-auto border-r border-line px-2 py-3">
        {people.map((p) => (
          <button
            key={p.id}
            type="button"
            aria-current={p.id === e.id || undefined}
            onClick={() => setId(p.id)}
            className={clsx("flex h-8 w-full items-center gap-2 rounded px-2 text-left", p.id === e.id ? "bg-moss-soft" : "hover:bg-hover")}
          >
            <span className="size-2 shrink-0 rounded-full" style={{ background: colorVar(p.color) }} />
            <span className="min-w-0 flex-1 truncate">{p.name}</span>
            <span className="num text-sm text-ink-2">{known.filter((k) => k.who === p.id).length}</span>
          </button>
        ))}
      </nav>
      <div className="min-w-0 flex-1 overflow-y-auto">
        <div className="mx-auto max-w-3xl px-8 pt-7 pb-10">
          <h2 className="font-serif text-2xl font-medium">{e.name}</h2>
          <p className="mt-1 text-ink-2">Everything the text states outright, in the order it is told.</p>
          {topics.map((t) => (
            <section key={t} className="mt-6">
              <h3 className="mb-2 font-medium">{TOPICS[t] ?? t[0]!.toUpperCase() + t.slice(1)}</h3>
              <div className="flex flex-col gap-2">
                {mine
                  .filter((k) => k.topic === t)
                  .slice(0, 40)
                  .map((k, i) => (
                    <Strip key={i} p={k.place} />
                  ))}
              </div>
            </section>
          ))}
        </div>
      </div>
    </div>
  );
}

export function Continuity() {
  const cast = useApp((s) => s.cast);
  const turn = useApp((s) => s.project?.turn ?? 0);
  const was = kept?.turn === turn ? kept : null;
  const [r, setR] = useState<Reading | null>(was?.reading ?? null);
  const [at, setAt] = useState<string | null>(was?.at ?? null);
  const [tab, setTab] = useState<"slips" | "known">(was?.tab ?? "slips");
  const [busy, setBusy] = useState(false);
  const [names, setNames] = useState(false);
  const [skip, setSkip] = useState(false);
  const [all, setAll] = useState(false);
  const list = useRef<HTMLDivElement>(null);
  const read = useCallback(async () => {
    setBusy(true);
    try {
      await saveAll();
      const x = await ipc.continuity();
      if (get().project?.turn === turn) setR(x);
    } catch (e) {
      fail(e);
    }
    setBusy(false);
  }, [turn]);
  useEffect(() => void read(), [read]);
  useEffect(() => {
    if (r) kept = { turn, reading: r, at, tab };
  }, [turn, r, at, tab]);

  const people = cast.some((e) => e.kind === "character");
  const open = r?.slips.filter((s) => !s.settled) ?? [];
  const done = r?.slips.filter((s) => s.settled) ?? [];
  const shown = [
    ...GROUPS.map(([label, kinds]) => ({ label, slips: open.filter((s) => kinds.includes(s.kind)) })),
    { label: "Meant this way", slips: all ? done : [] },
  ].filter((g) => g.slips.length);
  const flat = shown.flatMap((g) => g.slips);
  const now = flat.find((s) => s.key === at) ?? flat[0];

  const settle = (s: ContinuitySlip) => {
    const to = !s.settled;
    const i = flat.findIndex((x) => x.key === s.key);
    const put = (v: boolean) => setR((r) => r && { ...r, slips: r.slips.map((x) => (x.key === s.key ? { ...x, settled: v } : x)) });
    put(to);
    if (to) setAt((flat[i + 1] ?? flat[i - 1])?.key ?? null);
    void attempt(ipc.continuitySettle(s.key, to).then(() => true)).then((ok) => {
      if (!ok) return put(!to);
      if (to)
        say({
          tone: "info",
          text: "Left as it is. It will not come up again.",
          action: {
            label: "Undo",
            run: () => {
              put(false);
              setAt(s.key);
              void attempt(ipc.continuitySettle(s.key, false));
            },
          },
        });
    });
  };
  const key = (e: KeyboardEvent) => {
    const d = e.key === "ArrowDown" ? 1 : e.key === "ArrowUp" ? -1 : 0;
    if (!d || !now) return;
    e.preventDefault();
    const n = flat[flat.indexOf(now) + d];
    if (!n) return;
    setAt(n.key);
    setTimeout(() => list.current?.querySelector<HTMLElement>("[aria-current]")?.focus(), 0);
  };

  if (names || (!people && !skip && r))
    return (
      <Names
        first={!people}
        onDone={() => {
          setNames(false);
          setSkip(true);
          void read();
        }}
      />
    );
  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <header className="flex min-h-11 shrink-0 items-center gap-3 border-b border-line px-4">
        <Segments
          label="Show"
          value={tab}
          options={[
            ["slips", "Slips"],
            ["known", "What the book says"],
          ]}
          onValue={setTab}
        />
        <p className="num min-w-0 flex-1 truncate text-sm text-ink-2" role="status">
          {busy
            ? "Reading the book"
            : r && `${plural(r.scenes, "scene")} and ${num(r.words)} words read on this computer. Nothing was sent anywhere or changed.`}
        </p>
        {busy && <CircleNotch size={16} className="animate-spin text-ink-2" />}
        <IconButton icon={ArrowsClockwise} label="Read the book again" disabled={busy} onClick={() => void read()} />
        <Menu
          items={() => [
            { label: "Find names in the text…", run: () => setNames(true) },
            { label: all ? "Hide what is meant" : `Show what is meant (${done.length})`, run: () => setAll(!all), off: !done.length },
          ]}
        >
          <IconButton icon={DotsThree} label="More" />
        </Menu>
      </header>
      {!r ? (
        <p className="flex flex-1 items-center justify-center gap-2 text-ink-2">
          {busy && <CircleNotch size={16} className="animate-spin" />}
          {busy ? "Reading the whole book" : "The book could not be read. Try again with the round arrow above."}
        </p>
      ) : tab === "known" ? (
        <Ledger known={r.known} />
      ) : !flat.length ? (
        <div className="grid flex-1 place-items-center">
          <Empty
            title={r.scenes ? "No slips found" : "Nothing to read yet"}
            action={
              <>
                {r.scenes > 0 && <Button onClick={() => setTab("known")}>See what the book says</Button>}
                {done.length > 0 && <Button onClick={() => setAll(true)}>Show what is meant ({done.length})</Button>}
              </>
            }
          >
            {r.scenes
              ? "Eyes, hair, scars, ages, family, deaths, dates, names and threads all agree as far as this check can tell. It reads plain statements, not hints, so an editor still finds more."
              : "Write a few scenes, or import a manuscript, and come back."}
          </Empty>
        </div>
      ) : (
        <div className="flex min-h-0 flex-1">
          <nav
            ref={list}
            aria-label="Slips"
            onKeyDown={key}
            className="w-[clamp(230px,30vw,360px)] shrink-0 overflow-y-auto border-r border-line pb-4"
          >
            {shown.map((g) => (
              <section key={g.label}>
                <h2 className="sticky top-0 z-10 flex justify-between bg-wall px-4 pt-3 pb-1 text-sm text-ink-2">
                  {g.label}
                  <span className="num">{g.slips.length}</span>
                </h2>
                {g.slips.map((s) => (
                  <button
                    key={s.key}
                    type="button"
                    aria-current={s === now || undefined}
                    tabIndex={s === now ? 0 : -1}
                    onClick={() => setAt(s.key)}
                    onDoubleClick={() => s.places[0] && toPlace(s.places[0])}
                    className={clsx(
                      "block w-full border-l-[3px] py-1.5 pr-3 pl-[13px] text-left focus-visible:-outline-offset-2",
                      s === now ? "border-flame bg-moss-soft" : "border-transparent hover:bg-hover",
                    )}
                  >
                    <span className="line-clamp-2 font-serif leading-5">{s.title}</span>
                    {s.guessed && <span className="text-sm text-ink-2">Less certain</span>}
                  </button>
                ))}
              </section>
            ))}
          </nav>
          <div className="min-w-0 flex-1 overflow-y-auto">
            {now && <Detail key={now.key} s={now} onSettle={settle} again={() => void read()} />}
          </div>
        </div>
      )}
    </div>
  );
}
