// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { BookOpen, FileArrowDown, Plus } from "@phosphor-icons/react";
import { openBook, openSample } from "@/app/actions";
import { run } from "@/app/commands";
import { attempt, openDialog, set, useApp } from "@/app/store";
import { Button, Tip } from "@/components/ui/controls";
import { Context } from "@/components/ui/overlays";
import { ipc, type Recent } from "@/lib/ipc";
import { num, when } from "@/lib/words";

const CLOTH = ["#4d5c33", "#7a3a22", "#3f4a4f", "#8a6420", "#5e3f57", "#2f5642", "#6b5136"];
const clothOf = (uid: string) => CLOTH[[...uid].reduce((a, c) => a + c.charCodeAt(0), 0) % CLOTH.length];
/** A spine as wide as the book is long. */
const thick = (words: number) => Math.round(44 + Math.min(70, Math.sqrt(words) * 0.16));

async function reload() {
  const recents = await attempt(ipc.recents());
  if (recents) set((s) => ({ boot: s.boot && { ...s.boot, recents } }));
}

function Spine({ r }: { r: Recent }) {
  const w = thick(r.words);
  const h = 222 + (([...r.uid].at(-1)?.charCodeAt(0) ?? 0) % 5) * 9;
  const open = () =>
    r.missing
      ? openDialog({ type: "rescue", path: r.path, uid: r.uid, title: r.title, reason: "The book file is not where it was." })
      : void openBook(r.path, r.uid, r.title);
  return (
    <Context
      items={() => [
        { label: "Open", run: open },
        { label: "Show in folder", run: () => void attempt(ipc.showInFolder(r.path)), off: r.missing },
        "-",
        { label: "Take off the shelf", run: () => void attempt(ipc.forgetRecent(r.path)).then(reload) },
      ]}
      render={<div className="flex shrink-0 flex-col items-center" />}
    >
      <Tip
        label={`${r.title}: ${num(r.words)} words, opened ${when(r.opened).replace(/^T|^Y/, (c) => c.toLowerCase())}${r.missing ? ". File not found." : ""}`}
        side="top"
      >
        <button
          type="button"
          onClick={open}
          aria-label={`Open ${r.title}`}
          style={{ width: w, height: h, background: r.missing ? "var(--press)" : clothOf(r.uid) }}
          className="group relative flex items-center justify-between rounded-t-[3px] px-1 text-[#f6efdc] shadow-[inset_7px_0_7px_-6px_rgb(255_255_255/0.28),inset_-8px_0_8px_-6px_rgb(0_0_0/0.4)] transition-transform duration-200 hover:-translate-y-2 focus-visible:-translate-y-2"
        >
          <span className="absolute inset-x-0 top-3 h-[3px] border-y border-current opacity-60" />
          <span className="absolute inset-x-0 bottom-9 h-[3px] border-y border-current opacity-60" />
          <span
            className="mx-auto max-h-[150px] overflow-hidden text-ellipsis whitespace-nowrap font-serif text-[19px] leading-[1.1] font-medium [writing-mode:vertical-rl]"
            style={{ marginBlock: "14px 40px" }}
          >
            {r.title}
          </span>
          {r.sample && <span className="absolute inset-x-0 bottom-2.5 text-center text-xs before:content-['sample']" />}
        </button>
      </Tip>
    </Context>
  );
}

export function Home() {
  const recents = useApp((s) => s.boot?.recents) ?? [];
  const busy = useApp((s) => !!s.busy);
  const last = recents.find((r) => !r.missing);
  return (
    <main className="flex min-h-0 flex-1 flex-col overflow-y-auto">
      <div className="mx-auto flex w-full max-w-[1040px] flex-1 flex-col px-10 pt-[7vh]">
        <h1 className="font-serif text-2xl font-medium">{recents.length ? "Your shelf" : "A place to write your novel"}</h1>
        <p className="mt-1 max-w-[56ch] text-base text-ink-2">
          {last ? (
            <>
              <button
                type="button"
                disabled={busy}
                className="text-moss underline underline-offset-4 hover:text-moss-hover"
                onClick={() => void openBook(last.path, last.uid, last.title)}
              >
                Go on with {last.title}
              </button>
              , or take another book from the shelf.
            </>
          ) : (
            "Write scene by scene, keep track of people and places, and turn the finished manuscript into an e-book and a printed one. Everything stays on this computer."
          )}
        </p>
        <div className="mt-5 flex flex-wrap gap-2">
          <Button tone="main" icon={Plus} disabled={busy} onClick={() => run("new-book")}>
            New book
          </Button>
          <Button icon={FileArrowDown} disabled={busy} onClick={() => run("import")}>
            Import a manuscript
          </Button>
          <Button icon={BookOpen} disabled={busy} onClick={() => run("open")}>
            Open a book file
          </Button>
          {!recents.some((r) => r.sample) && (
            <Button tone="quiet" disabled={busy} onClick={() => void openSample()}>
              Look around in a sample
            </Button>
          )}
        </div>
        <div className="mt-auto pt-10 pb-[9vh]">
          <div className="flex min-h-[260px] items-end gap-[3px] overflow-x-auto px-6 pt-4 [scrollbar-width:thin]">
            {recents.map((r) => (
              <Spine key={r.path} r={r} />
            ))}
            {!recents.length && (
              <button
                type="button"
                disabled={busy}
                onClick={() => void openSample()}
                style={{ width: 62, height: 236, background: CLOTH[0] }}
                className="relative rounded-t-[3px] text-[#f6efdc] shadow-[inset_7px_0_7px_-6px_rgb(255_255_255/0.28),inset_-8px_0_8px_-6px_rgb(0_0_0/0.4)] transition-transform duration-200 hover:-translate-y-2"
              >
                <span className="mx-auto font-serif text-[19px] font-medium [writing-mode:vertical-rl]">The Secret Garden</span>
                <span className="absolute inset-x-0 bottom-2.5 text-center text-xs">sample</span>
              </button>
            )}
          </div>
          {/* The shelf board. */}
          <div className="h-3 rounded-[2px] bg-(--board) shadow-[0_10px_18px_-8px_rgb(40_30_10/0.5)]" />
        </div>
      </div>
    </main>
  );
}
