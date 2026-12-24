// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { useState } from "react";
import { createBook, pickTarget } from "@/app/actions";
import { COMMANDS } from "@/app/commands";
import { attempt, type Dialog as D, openDialog, set, useApp } from "@/app/store";
import { Button, Choice, Labeled, NumberField, TextField } from "@/components/ui/controls";
import { Dialog } from "@/components/ui/overlays";
import { pace } from "@/features/record/days";
import { type Book, type Goals, ipc } from "@/lib/ipc";
import { isMac, keyText } from "@/lib/system";
import { treeOf } from "@/lib/tree";
import { num, plural } from "@/lib/words";

const close = () => openDialog(null);

export function Confirm({ d }: { d: Extract<D, { type: "confirm" }> }) {
  return (
    <Dialog
      title={d.title}
      text={d.text}
      width={430}
      onClose={close}
      footer={
        <>
          <Button data-first onClick={close}>
            Cancel
          </Button>
          <Button
            tone={d.danger ? "danger" : "main"}
            onClick={() => {
              close();
              d.run();
            }}
          >
            {d.action}
          </Button>
        </>
      }
    />
  );
}

export function NewBook() {
  const last = useApp((s) => s.boot?.recents.find((r) => !r.sample)?.author) ?? "";
  const dir = useApp((s) => s.boot?.booksDir);
  const [title, setTitle] = useState("");
  const [author, setAuthor] = useState(last);
  const [path, setPath] = useState<string | null>(null);
  const go = () => {
    close();
    void createBook(title, author, path);
  };
  return (
    <Dialog
      title="New book"
      onClose={close}
      footer={
        <>
          <Button onClick={close}>Cancel</Button>
          <Button tone="main" onClick={go}>
            Start writing
          </Button>
        </>
      }
    >
      <form
        className="flex flex-col gap-3.5"
        onSubmit={(e) => {
          e.preventDefault();
          go();
        }}
      >
        <TextField data-first label="Working title" value={title} onValue={setTitle} placeholder="You can change it at any time" />
        <TextField label="Author" value={author} onValue={setAuthor} />
        <div>
          <span className="text-sm text-ink-2">Kept in</span>
          <div className="flex items-start gap-2">
            <p className="min-w-0 flex-1 pt-1 [overflow-wrap:anywhere]">{path ?? dir}</p>
            <Button
              onClick={() =>
                void pickTarget("Where should the book live?", `${title.trim() || "Untitled book"}.quillstead`, [
                  { name: "Quillstead book", extensions: ["quillstead"] },
                ]).then((p) => p && setPath(p))
              }
            >
              Change
            </Button>
          </div>
        </div>
        <button type="submit" hidden />
      </form>
    </Dialog>
  );
}

const LANGS: [string, string][] = [
  ["en-GB", "English (UK)"],
  ["en-US", "English (US)"],
  ["en-AU", "English (Australia)"],
  ["en-CA", "English (Canada)"],
  ["de", "German"],
  ["fr", "French"],
  ["es", "Spanish"],
  ["it", "Italian"],
  ["nl", "Dutch"],
  ["pt", "Portuguese"],
  ["sv", "Swedish"],
  ["da", "Danish"],
  ["nb", "Norwegian"],
  ["pl", "Polish"],
];
/** The check digit catches a mistyped ISBN before a shop does. */
export function isbnFault(s: string): string | undefined {
  const d = s.replace(/[\s-]/g, "");
  if (!d) return undefined;
  if (!/^\d{13}$/.test(d)) return "An ISBN has 13 digits.";
  const sum = [...d].reduce((a, c, i) => a + Number(c) * (i % 2 ? 3 : 1), 0);
  return sum % 10 ? "One of these digits is wrong." : undefined;
}

export function Details() {
  const book = useApp((s) => s.book);
  const [b, setB] = useState<Book | null>(book);
  if (!b) return null;
  const put = (c: Partial<Book>) => setB({ ...b, ...c });
  const text = (k: keyof Book, label: string, hint?: string, error?: string) => (
    <TextField label={label} hint={hint} error={error} value={String(b[k] ?? "")} onValue={(v) => put({ [k]: v })} />
  );
  const save = async () => {
    const x = { ...b, title: b.title.trim() || "Untitled book" };
    if ((await attempt(ipc.metaSet("book", x).then(() => true))) === undefined) return;
    set({ book: x });
    close();
  };
  return (
    <Dialog
      title="Book details"
      text="Used on the title and copyright pages, in the e-book and in the manuscript."
      width={620}
      onClose={close}
      footer={
        <>
          <Button onClick={close}>Cancel</Button>
          <Button tone="main" disabled={!!isbnFault(b.isbnPrint) || !!isbnFault(b.isbnEbook)} onClick={() => void save()}>
            Save
          </Button>
        </>
      }
    >
      <div className="grid grid-cols-2 gap-x-4 gap-y-3 pb-1">
        <TextField data-first label="Title" value={b.title} onValue={(title) => put({ title })} />
        {text("subtitle", "Subtitle")}
        {text("author", "Author, as printed")}
        <Choice
          label="Language"
          value={b.language}
          options={LANGS.some((l) => l[0] === b.language) ? LANGS : [[b.language, b.language], ...LANGS]}
          onValue={(language) => put({ language })}
        />
        {text("series", "Series")}
        {text("seriesNumber", "Number in the series")}
        {text("publisher", "Publisher or imprint")}
        {text("year", "Year of publication")}
        {text("isbnPrint", "ISBN, print", undefined, isbnFault(b.isbnPrint))}
        {text("isbnEbook", "ISBN, e-book", undefined, isbnFault(b.isbnEbook))}
        <div className="col-span-2">
          <Labeled label="Description" hint="Shops show this under the title.">
            {(id) => (
              <textarea id={id} rows={3} className="field" value={b.description} onChange={(e) => put({ description: e.target.value })} />
            )}
          </Labeled>
        </div>
        <div className="col-span-2">
          <Labeled label="Rights line" hint="Leave empty for the usual “All rights reserved”.">
            {(id) => <textarea id={id} rows={2} className="field" value={b.rights} onChange={(e) => put({ rights: e.target.value })} />}
          </Labeled>
        </div>
        {text("legalName", "Your real name", "Only on the manuscript you send out.")}
        <Labeled label="Address, email, phone" hint="Only on the manuscript's title page.">
          {(id) => <textarea id={id} rows={3} className="field" value={b.contact} onChange={(e) => put({ contact: e.target.value })} />}
        </Labeled>
      </div>
    </Dialog>
  );
}

const DAYS = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
export function GoalsDialog() {
  const goals = useApp((s) => s.goals);
  const total = treeOf(useApp((s) => s.nodes)).total;
  const today = useApp((s) => s.today.day);
  const [g, setG] = useState<Goals>(goals);
  const p = pace(g, total, today || new Date().toISOString().slice(0, 10));
  const save = async () => {
    if ((await attempt(ipc.metaSet("goals", g).then(() => true))) === undefined) return;
    set({ goals: g });
    close();
  };
  return (
    <Dialog
      title="Goals and deadline"
      text="All of this is optional. Nothing pops up when you miss a day."
      onClose={close}
      footer={
        <>
          <Button onClick={close}>Cancel</Button>
          <Button tone="main" onClick={() => void save()}>
            Save
          </Button>
        </>
      }
    >
      <div className="grid grid-cols-2 gap-x-4 gap-y-3.5 pb-1">
        <NumberField
          label="Words on a writing day"
          empty="No goal"
          unit="words"
          step={50}
          min={0}
          max={50_000}
          value={g.daily || null}
          onValue={(v) => setG((g) => ({ ...g, daily: v ?? 0 }))}
        />
        <div />
        <NumberField
          label="Length of the book"
          empty="Open"
          unit="words"
          step={5000}
          min={0}
          max={2_000_000}
          value={g.total || null}
          onValue={(v) => setG((g) => ({ ...g, total: v ?? 0 }))}
        />
        <Labeled label="Finish the draft by">
          {(id) => (
            <input
              id={id}
              type="date"
              className="field"
              min={today}
              value={g.deadline}
              onChange={(e) => setG((g) => ({ ...g, deadline: e.target.value }))}
            />
          )}
        </Labeled>
        <div className="col-span-2">
          <span className="text-sm text-ink-2">Days off. They never break a run.</span>
          <div className="mt-1 flex gap-1">
            {[1, 2, 3, 4, 5, 6, 0].map((d) => {
              const on = g.rest.includes(d);
              return (
                <button
                  key={d}
                  type="button"
                  aria-pressed={on}
                  aria-label={`${DAYS[d]!.slice(0, 3)}, day off`}
                  onClick={() => setG({ ...g, rest: on ? g.rest.filter((x) => x !== d) : [...g.rest, d] })}
                  className={`h-[30px] flex-1 rounded border ${on ? "border-moss bg-moss-soft" : "border-line hover:bg-hover"}`}
                >
                  {DAYS[d]!.slice(0, 3)}
                </button>
              );
            })}
          </div>
        </div>
        {p && (
          <p className="num col-span-2 text-ink-2">
            {total >= g.total
              ? "You are already there."
              : `That is ${plural(p.each, "word")} on each of ${plural(p.days, "writing day")}, from ${num(total)} now.`}{" "}
            {total < g.total && g.daily !== p.each && (
              <button
                type="button"
                className="text-moss underline underline-offset-2"
                onClick={() => setG((g) => ({ ...g, daily: p.each }))}
              >
                Use this as the daily goal
              </button>
            )}
          </p>
        )}
      </div>
    </Dialog>
  );
}

export function Shortcuts() {
  const groups = ["Write", "Structure", "View", "Tools", "Book", "Program"] as const;
  return (
    <Dialog title="Keyboard shortcuts" width={760} scrolls onClose={close}>
      <div className="columns-2 gap-10 pb-4">
        {groups.map((g) => (
          <section key={g} className="mb-5 break-inside-avoid">
            <h3 className="mb-1 font-serif text-lg font-medium">{g}</h3>
            <dl>
              {COMMANDS.filter((c) => c.group === g && c.keys).map((c) => (
                <div key={c.id} className="flex h-7 items-center gap-4 border-t border-line/70">
                  <dt className="min-w-0 flex-1 truncate">{c.label.replace("…", "")}</dt>
                  <dd className="num text-sm text-ink-2">{keyText(c.keys!)}</dd>
                </div>
              ))}
            </dl>
          </section>
        ))}
        <section className="mb-5 break-inside-avoid">
          <h3 className="mb-1 font-serif text-lg font-medium">In the binder</h3>
          <dl>
            {[
              ["Open", "Enter"],
              ["Rename", "F2"],
              ["Move up or down", isMac ? "⌥↑ ↓" : "Alt+↑ ↓"],
              ["Fold or unfold", "← →"],
              ["Choose several", `${isMac ? "⌘" : "Ctrl"} or Shift and click`],
              ["Move to Trash", "Delete"],
            ].map(([a, b]) => (
              <div key={a} className="flex h-7 items-center gap-4 border-t border-line/70">
                <dt className="flex-1">{a}</dt>
                <dd className="text-sm text-ink-2">{b}</dd>
              </div>
            ))}
          </dl>
        </section>
      </div>
    </Dialog>
  );
}
