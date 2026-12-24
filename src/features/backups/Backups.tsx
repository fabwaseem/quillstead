// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import clsx from "clsx";
import { useEffect, useState } from "react";
import { change, enterWith, openBook } from "@/app/actions";
import { apply, attempt, openDialog, say, set, useApp } from "@/app/store";
import { Button, Empty } from "@/components/ui/controls";
import { Dialog } from "@/components/ui/overlays";
import { type Backup, ipc, type Recovery as Rec } from "@/lib/ipc";
import { num, plural, when } from "@/lib/words";

const WHY: Record<string, string> = {
  open: "when the book was opened",
  timer: "while you wrote",
  close: "when the book was closed",
  manual: "by you",
  restore: "before a restore",
};
const close = () => openDialog(null);

function List({ uid, title, onRestore }: { uid: string; title: string; onRestore: (b: Backup) => void }) {
  const [list, setList] = useState<Backup[] | null>(null);
  const [on, setOn] = useState<Backup | null>(null);
  const [inside, setInside] = useState<[string, number][] | null>(null);
  useEffect(() => {
    void attempt(ipc.backupsOf(uid)).then((l) => {
      setList(l ?? []);
      setOn(l?.[0] ?? null);
    });
  }, [uid]);
  useEffect(() => {
    setInside(null);
    if (on) void attempt(ipc.backupPeek(uid, on.path)).then((x) => x && setInside(x));
  }, [on, uid]);
  if (list && !list.length)
    return (
      <Empty title="No backups yet">
        Quillstead makes one each time you open or close a book that changed, and every 20 minutes while you write.
      </Empty>
    );
  return (
    <div className="grid h-[380px] grid-cols-[1.15fr_1fr] gap-4">
      <ul className="overflow-y-auto border border-line bg-page p-1" aria-label={`Backups of ${title}`}>
        {list?.map((b) => (
          <li key={b.path}>
            <button
              type="button"
              aria-pressed={b === on}
              onClick={() => setOn(b)}
              className={clsx("flex w-full items-center gap-3 rounded px-2 py-1 text-left", b === on ? "bg-moss-soft" : "hover:bg-hover")}
            >
              <span className="min-w-0 flex-1">
                <span className="num block">{when(b.at)}</span>
                <span className="block text-sm text-ink-2">Made {WHY[b.reason] ?? b.reason}</span>
              </span>
              <span className="num text-sm text-ink-2">{plural(b.words, "word")}</span>
            </button>
          </li>
        ))}
      </ul>
      <div className="flex min-h-0 flex-col">
        <h3 className="font-serif text-lg font-medium">Inside this backup</h3>
        {/* biome-ignore lint/a11y/noNoninteractiveTabindex: a list that scrolls has to be reachable for the arrow keys */}
        <ul aria-label="Inside this backup" tabIndex={0} className="min-h-0 flex-1 overflow-y-auto">
          {inside?.map(([name, words], i) => (
            <li key={i} className="flex h-[26px] items-center gap-3 border-t border-line/70">
              <span className="min-w-0 flex-1 truncate font-serif">{name || `Chapter ${i + 1}`}</span>
              <span className="num text-sm text-ink-2">{num(words)}</span>
            </li>
          ))}
        </ul>
        <Button tone="main" className="mt-3" disabled={!on || !inside} onClick={() => on && onRestore(on)}>
          Go back to this backup
        </Button>
      </div>
    </div>
  );
}

export function Backups() {
  const p = useApp((s) => s.project);
  const title = useApp((s) => s.book?.title) ?? "";
  if (!p) return null;
  return (
    <Dialog
      title="Backups"
      text="Whole copies of the book, kept on this computer apart from the book itself."
      width={700}
      onClose={close}
      footer={
        <>
          <Button tone="quiet" className="mr-auto" onClick={() => openDialog({ type: "settings", tab: "backups" })}>
            Backup settings
          </Button>
          <Button
            onClick={() => {
              close();
              void attempt(ipc.backupNow("manual")).then((b) => {
                if (b) say({ tone: "good", text: "Backed up." });
                openDialog({ type: "backups" });
              });
            }}
          >
            Back up now
          </Button>
        </>
      }
    >
      <List
        uid={p.uid}
        title={title}
        onRestore={(b) =>
          openDialog({
            type: "confirm",
            title: `Go back to ${when(b.at).replace(/^[TY]/, (c) => c.toLowerCase())}?`,
            text: "The whole book returns to that state. The book as it is now is kept as a backup first, so you can change your mind.",
            action: "Go back",
            run: () =>
              void enterWith(() => ipc.backupRestore(p.uid, b.path, p.path), "Restoring the backup").then(
                (ok) => ok && say({ tone: "good", text: "The book is back as it was then." }),
              ),
          })
        }
      />
    </Dialog>
  );
}

/** A book that will not open is never a dead end: offer its backups. */
export function Rescue({ path, uid, title, reason }: { path: string; uid: string; title: string; reason: string }) {
  return (
    <Dialog
      title={`${title || "This book"} did not open`}
      text={`${reason} Quillstead keeps its own copies, and any of them can take its place. A damaged file is set aside, not deleted.`}
      width={700}
      onClose={close}
      footer={
        <Button
          onClick={() => {
            close();
            void openBook(path, uid, title);
          }}
        >
          Try again
        </Button>
      }
    >
      <List
        uid={uid}
        title={title}
        onRestore={(b) => {
          close();
          void enterWith(() => ipc.backupRestore(uid, b.path, path), "Restoring the backup").then(
            (ok) => ok && say({ tone: "good", text: `Restored from ${when(b.at)}.` }),
          );
        }}
      />
    </Dialog>
  );
}

/** Scenes that could not be written into the book last time. */
export function Recovery({ items }: { items: Rec[] }) {
  const use = async (r: Rec, keep: boolean) => {
    if (keep) {
      const ok = await change(async () => (await ipc.recoveryUse(r.file, true))!);
      if (!ok) return;
    } else {
      const p = await attempt(ipc.recoveryUse(r.file, false));
      if (p) apply(p);
    }
    const left = items.filter((x) => x.file !== r.file);
    set({ dialog: left.length ? { type: "recovery", items: left } : null, snapStamp: Date.now() });
  };
  return (
    <Dialog
      title="Words from last time"
      text="The book file could not be written then, so Quillstead kept these scenes safe on this computer. If you use one, the version now in the book stays as a snapshot."
      width={540}
      onClose={close}
    >
      <ul className="pb-3">
        {items.map((r) => (
          <li key={r.file} className="flex items-center gap-2 border-t border-line py-2.5">
            <div className="min-w-0 flex-1">
              <p className="truncate font-serif">{r.title || "Untitled scene"}</p>
              <p className="num text-sm text-ink-2">
                {when(r.at)}, {plural(r.words, "word")}
              </p>
            </div>
            <Button tone="quiet" onClick={() => void use(r, false)}>
              Drop it
            </Button>
            <Button tone="main" onClick={() => void use(r, true)}>
              Use it
            </Button>
          </li>
        ))}
      </ul>
    </Dialog>
  );
}
