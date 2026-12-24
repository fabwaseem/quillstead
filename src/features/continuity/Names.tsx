// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { CircleNotch } from "@phosphor-icons/react";
import { useEffect, useState } from "react";
import { change, refreshMentions, saveAll } from "@/app/actions";
import { attempt, say } from "@/app/store";
import { Button, Empty } from "@/components/ui/controls";
import { type CastKind, ipc, type Newcomer } from "@/lib/ipc";
import { keyText } from "@/lib/system";
import { num, plural } from "@/lib/words";

/** Reads the names out of the book, so that a finished manuscript does not need its cast typed in again. */
export function Names({ onDone, first }: { onDone: () => void; first?: boolean }) {
  const [list, setList] = useState<Newcomer[] | null>(null);
  const [on, setOn] = useState<Set<string>>(new Set());
  const [kinds, setKinds] = useState<Record<string, CastKind>>({});
  useEffect(() => {
    let old = false;
    void saveAll()
      .then(() => attempt(ipc.namesFind()))
      .then((l) => {
        if (old) return;
        setList(l ?? []);
        // The ones that are plainly somebody; the long tail is for the writer to judge.
        setOn(new Set((l ?? []).filter((n) => n.count >= 10).map((n) => n.name)));
      });
    return () => {
      old = true;
    };
  }, []);
  const kind = (n: Newcomer) => kinds[n.name] ?? n.kind;
  const add = async () => {
    const people = (list ?? []).filter((n) => on.has(n.name)).map((n) => ({ name: n.name, aliases: n.aliases, kind: kind(n) }));
    if (!(await change(() => ipc.castAdd(people)))) return;
    refreshMentions(0);
    say({
      tone: "good",
      text: `${plural(people.length, "name")} added to the cast.`,
      hint: `${keyText("Ctrl+Alt+Z")} takes them out again.`,
    });
    onDone();
  };
  if (!list)
    return (
      <p className="flex flex-1 items-center justify-center gap-2 text-ink-2">
        <CircleNotch size={16} className="animate-spin" />
        Reading the names
      </p>
    );
  if (!list.length)
    return (
      <div className="grid flex-1 place-items-center">
        <Empty title={first ? "No names to go by yet" : "No new names"} action={<Button onClick={onDone}>Back</Button>}>
          {first
            ? "A name is suggested here once it turns up at least four times. Write on, or add people yourself in Cast."
            : "Every name that comes up often is already in the cast."}
        </Empty>
      </div>
    );
  return (
    <section aria-label="Names in the book" className="flex min-h-0 flex-1 flex-col items-center px-6 pt-7">
      <div className="flex min-h-0 w-full max-w-2xl flex-1 flex-col">
        <h1 className="font-serif text-2xl font-medium">Who is in this book?</h1>
        <p className="mt-1 mb-4 max-w-prose text-ink-2">
          These names come up often. Tick the ones worth following. They go into the cast, and every eye colour, age and date is then
          checked against them.
        </p>
        <ul className="min-h-0 flex-1 overflow-y-auto border-y border-line-strong/60">
          {list.map((n) => (
            <li key={n.name} className="flex items-center gap-3 border-b border-line/70 pr-1 last:border-0 hover:bg-hover/50">
              <label className="flex min-h-9 min-w-0 flex-1 items-center gap-3 py-1 pl-1">
                <input
                  type="checkbox"
                  className="size-4 shrink-0 accent-moss"
                  checked={on.has(n.name)}
                  onChange={(e) => {
                    const s = new Set(on);
                    if (e.target.checked) s.add(n.name);
                    else s.delete(n.name);
                    setOn(s);
                  }}
                />
                <span className="min-w-0 truncate font-serif text-lg">
                  {n.name}
                  {n.aliases.length > 0 && <span className="ml-2 font-sans text-base text-ink-2">also {n.aliases.join(", ")}</span>}
                </span>
              </label>
              <span className="num shrink-0 text-sm text-ink-2">
                {num(n.count)} in {plural(n.scenes, "scene")}
              </span>
              <select
                aria-label={`What ${n.name} is`}
                value={kind(n)}
                onChange={(e) => setKinds({ ...kinds, [n.name]: e.target.value as CastKind })}
                className="field h-7! w-28! shrink-0 py-0!"
              >
                <option value="character">Character</option>
                <option value="place">Place</option>
              </select>
            </li>
          ))}
        </ul>
        <div className="flex items-center gap-2 py-4">
          <Button tone="main" disabled={!on.size} onClick={() => void add()}>
            {on.size ? `Add ${plural(on.size, "name")} to the cast` : "Add to the cast"}
          </Button>
          <Button tone="quiet" onClick={onDone}>
            {first ? "Go on without" : "Back"}
          </Button>
          <span className="flex-1" />
          <Button tone="quiet" onClick={() => setOn(on.size === list.length ? new Set() : new Set(list.map((n) => n.name)))}>
            {on.size === list.length ? "Tick none" : "Tick all"}
          </Button>
        </div>
      </div>
    </section>
  );
}
