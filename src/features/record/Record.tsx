// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { useEffect, useMemo, useState } from "react";
import { saveAll } from "@/app/actions";
import { attempt, openDialog, useApp } from "@/app/store";
import { Button } from "@/components/ui/controls";
import { ipc, type WritingRecord } from "@/lib/ipc";
import { treeOf } from "@/lib/tree";
import { num, plural } from "@/lib/words";
import { byDay, type DaySum, pace, shift, streak, weekday } from "./days";

const nice = (day: string, o: Intl.DateTimeFormatOptions = { weekday: "long", day: "numeric", month: "long" }) =>
  new Date(`${day}T12:00:00`).toLocaleDateString("en-GB", o);
const mins = (ms: number) => {
  const m = Math.max(1, Math.round(ms / 60_000));
  return m < 60 ? `${m} min` : `${Math.floor(m / 60)} h ${m % 60} min`;
};

const WEEKS = 26;
/** The cottage by night: one window for every evening, lit when you wrote. */
function Windows({ days, today, goal }: { days: Map<string, DaySum>; today: string; goal: number }) {
  const [tip, setTip] = useState<string | null>(null);
  const start = shift(today, -(((weekday(today) + 6) % 7) + (WEEKS - 1) * 7));
  const top = Math.max(200, goal, ...[...days.values()].map((d) => d.added));
  const W = 30;
  const H = 22;
  const months: { x: number; label: string }[] = [];
  const cells = [];
  for (let w = 0; w < WEEKS; w++)
    for (let d = 0; d < 7; d++) {
      const day = shift(start, w * 7 + d);
      if (d === 0 && (w === 0 || day.slice(5, 7) !== shift(day, -7).slice(5, 7)))
        months.push({ x: w * W, label: nice(day, { month: "short" }) });
      if (day > today) continue;
      const x = days.get(day);
      const lit = x && x.added > 0 ? 0.35 + 0.65 * Math.sqrt(Math.min(1, x.added / top)) : 0;
      cells.push(
        <g key={day} transform={`translate(${w * W} ${d * H})`} onMouseEnter={() => setTip(day)} onMouseLeave={() => setTip(null)}>
          <rect x="5" y="2" width="19" height="17" rx="1" fill="var(--pane)" stroke="var(--frame)" strokeWidth="1.5" />
          {lit > 0 && <rect x="5.75" y="2.75" width="17.5" height="15.5" fill="var(--flame)" opacity={lit} />}
          <path d="M14.5 2v17M5 10.5h19" stroke="var(--frame)" strokeWidth="1.2" />
          {goal > 0 && x && x.added >= goal && <circle cx="14.5" cy="10.5" r="2.6" fill="var(--page)" stroke="var(--frame)" />}
          {day === today && <path d="M4 21.2h21" stroke="var(--candle)" strokeWidth="2" />}
        </g>,
      );
    }
  const t = tip ? days.get(tip) : undefined;
  return (
    <figure>
      <div className="overflow-x-auto">
        <svg
          viewBox={`0 -20 ${WEEKS * W} ${7 * H + 22}`}
          className="w-full max-w-[980px] min-w-[620px]"
          role="img"
          aria-label={`Writing over the last ${WEEKS} weeks`}
        >
          {months
            .filter((m, i) => (months[i + 1]?.x ?? Infinity) - m.x > 40)
            .map((m) => (
              <text key={m.x} x={m.x + 5} y="-7" fontSize="11.5" fill="var(--ink-2)">
                {m.label}
              </text>
            ))}
          {cells}
        </svg>
      </div>
      <figcaption className="num mt-1 h-5 text-sm text-ink-2">
        {tip
          ? `${nice(tip)}: ${t?.added ? `${plural(t.added, "word")} in ${mins(t.ms)}` : "a dark window, and that is fine"}`
          : `A lit window is an evening you wrote; brighter means more words.${goal ? " A round knob marks a goal reached." : ""}`}
      </figcaption>
    </figure>
  );
}

function Growth({ totals, target, deadline, today }: { totals: [string, number][]; target: number; deadline: string; today: string }) {
  if (totals.length < 2) return null;
  const first = totals[0]![0];
  const end = deadline > today ? deadline : today;
  const x0 = Date.parse(first);
  const span = Math.max(86_400_000, Date.parse(end) - x0);
  const top = Math.max(target, ...totals.map((t) => t[1])) * 1.06;
  const xOf = (d: string) => 52 + ((Date.parse(d) - x0) / span) * 640;
  const yOf = (w: number) => 170 - (w / top) * 156;
  const step = [1000, 2000, 5000, 10_000, 20_000, 25_000, 50_000, 100_000, 200_000].find((s) => top / s <= 5) ?? 500_000;
  const ticks = Array.from({ length: Math.floor(top / step) + 1 }, (_, i) => i * step);
  const line = totals.map(([d, w], i) => `${i ? "L" : "M"}${xOf(d).toFixed(1)} ${yOf(w).toFixed(1)}`).join("");
  const last = totals.at(-1)!;
  return (
    <svg
      viewBox="0 0 720 196"
      className="w-full max-w-[760px]"
      role="img"
      aria-label={`The book has grown from ${num(totals[0]![1])} to ${num(last[1])} words`}
    >
      {ticks.map((t) => (
        <g key={t}>
          <path d={`M52 ${yOf(t)}H700`} stroke="var(--line)" strokeWidth="0.8" />
          <text x="46" y={yOf(t) + 4} textAnchor="end" fontSize="11.5" fill="var(--ink-2)">
            {t >= 1000 ? `${t / 1000}k` : t}
          </text>
        </g>
      ))}
      {target > 0 && deadline > today && (
        <path
          d={`M${xOf(last[0])} ${yOf(last[1])}L${xOf(deadline)} ${yOf(target)}`}
          stroke="var(--candle)"
          strokeWidth="1.5"
          strokeDasharray="4 4"
          fill="none"
        />
      )}
      <path d={`${line}L${xOf(last[0])} 170L${xOf(first)} 170Z`} fill="var(--moss)" opacity="0.14" />
      <path d={line} fill="none" stroke="var(--moss)" strokeWidth="2" strokeLinejoin="round" />
      <circle cx={xOf(last[0])} cy={yOf(last[1])} r="3.5" fill="var(--moss)" />
      <text x="52" y="188" fontSize="11.5" fill="var(--ink-2)">
        {nice(first, { day: "numeric", month: "short", year: "numeric" })}
      </text>
      <text x="700" y="188" fontSize="11.5" fill="var(--ink-2)" textAnchor="end">
        {deadline > today ? `deadline, ${nice(deadline, { day: "numeric", month: "short", year: "numeric" })}` : "today"}
      </text>
    </svg>
  );
}

export function Record() {
  const goals = useApp((s) => s.goals);
  const today = useApp((s) => s.today);
  const nodes = useApp((s) => s.nodes);
  const [r, setR] = useState<WritingRecord | null>(null);
  // biome-ignore lint/correctness/useExhaustiveDependencies: read again when today's words change
  useEffect(() => {
    void saveAll().then(() => attempt(ipc.record()).then((x) => x && setR(x)));
  }, [today.added]);
  const days = useMemo(() => byDay(r?.sittings ?? []), [r]);
  if (!r) return <div className="flex-1" />;
  const total = treeOf(nodes).total;
  const s = streak(days, r.today, goals.rest);
  const p = pace(goals, total, r.today);
  const wrote = days.get(r.today)?.added ?? 0;
  const lately = [...days.values()].filter((d) => d.added > 0 && d.day > shift(r.today, -28));
  const mean = lately.length ? Math.round(lately.reduce((a, d) => a + d.added, 0) / lately.length) : 0;
  const lead = !days.size
    ? "Your first evening will light the first window."
    : wrote && goals.daily && wrote >= goals.daily
      ? `${plural(wrote, "word")} today. That is the goal, so the rest of the evening is yours.`
      : wrote
        ? `${plural(wrote, "word")} today${s.now > 1 ? `, day ${s.now} in a row` : ""}.`
        : s.now > 1
          ? `${s.now} days in a row up to now.`
          : "The desk is where you left it.";
  return (
    <div data-record className="min-h-0 flex-1 overflow-y-auto px-9 py-7">
      <div className="mx-auto flex max-w-[980px] flex-col gap-8">
        <header className="flex items-start gap-6">
          <div className="min-w-0 flex-1">
            <h1 className="font-serif text-2xl font-medium">Writing record</h1>
            <p className="mt-1 text-base text-ink-2">{lead}</p>
          </div>
          <Button onClick={() => openDialog({ type: "goals" })}>Goals and deadline</Button>
        </header>
        <Windows days={days} today={r.today} goal={goals.daily} />
        <dl className="num grid grid-cols-[repeat(auto-fit,minmax(150px,1fr))] gap-x-8 gap-y-4 border-y border-line py-4 [&_dd]:font-serif [&_dd]:text-xl [&_dd]:leading-7 [&_dt]:text-sm [&_dt]:text-ink-2">
          <div>
            <dt>In a row now</dt>
            <dd>{plural(s.now, "day")}</dd>
          </div>
          <div>
            <dt>Longest run</dt>
            <dd>{plural(s.best, "day")}</dd>
          </div>
          <div>
            <dt>On a writing day, lately</dt>
            <dd>{mean ? plural(mean, "word") : "–"}</dd>
          </div>
          <div>
            <dt>The book</dt>
            <dd>
              {num(total)}
              {goals.total > 0 && <span className="text-base text-ink-2"> of {num(goals.total)}</span>}
            </dd>
          </div>
        </dl>
        {(r.totals.length > 1 || p) && (
          <section>
            <h2 className="mb-1 font-serif text-lg font-medium">How the book grows</h2>
            {p && (
              <p className="num mb-2 text-ink-2">
                {total >= goals.total
                  ? "You are past your target length. Everything from here is a gift to the second draft."
                  : `${plural(p.each, "word")} on each of the ${plural(p.days, "writing day")} left reaches ${num(goals.total)} by ${nice(goals.deadline, { day: "numeric", month: "long", year: "numeric" })}.${mean >= p.each ? " Your usual evening is more than that." : ""}`}
              </p>
            )}
            <Growth totals={r.totals} target={goals.total} deadline={goals.deadline} today={r.today} />
          </section>
        )}
        {r.sittings.length > 0 && (
          <section>
            <h2 className="mb-1 font-serif text-lg font-medium">Sittings</h2>
            <table className="num w-full max-w-[760px]">
              <thead className="text-left text-sm text-ink-2 [&_th]:font-normal">
                <tr>
                  <th>Day</th>
                  <th>Time</th>
                  <th className="text-right">At the desk</th>
                  <th className="text-right">Written</th>
                  <th className="text-right">Cut</th>
                </tr>
              </thead>
              <tbody>
                {r.sittings.slice(0, 60).map((x) => (
                  <tr key={x.started} className="h-7 border-t border-line/70">
                    <td>{nice(x.day)}</td>
                    <td>{new Date(x.started).toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" })}</td>
                    <td className="text-right">{mins(x.ended - x.started)}</td>
                    <td className="text-right">{num(x.added)}</td>
                    <td className="text-right text-ink-2">{num(x.removed)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
            {r.sittings.length > 60 && (
              <p className="mt-2 text-sm text-ink-2">The latest 60 of {num(r.sittings.length)}. All of them count in the figures above.</p>
            )}
          </section>
        )}
      </div>
    </div>
  );
}
