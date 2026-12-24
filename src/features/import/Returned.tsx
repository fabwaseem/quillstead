// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { CircleNotch, FileText } from "@phosphor-icons/react";
import { useEffect, useState } from "react";
import { change, goTo, pickFile, saveAll } from "@/app/actions";
import { openDialog, say, set, useApp } from "@/app/store";
import { Button } from "@/components/ui/controls";
import { Dialog } from "@/components/ui/overlays";
import { type AppError, type Returned as Found, ipc, isError } from "@/lib/ipc";
import { nameOf, treeOf } from "@/lib/tree";
import { num, plural } from "@/lib/words";

const close = () => openDialog(null);

/** The Word file an editor sends back, taken apart into the scenes it came from. */
export function Returned({ path: given }: { path?: string }) {
  const nodes = useApp((s) => s.nodes);
  const [path, setPath] = useState(given ?? "");
  const [f, setF] = useState<Found | null>(null);
  const [error, setError] = useState<AppError | null>(null);
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    if (!path) return;
    let old = false;
    setF(null);
    setError(null);
    void saveAll()
      .then(() => ipc.returnedRead(path))
      .then(
        (x) => !old && setF(x),
        (e) => !old && isError(e) && setError(e),
      );
    return () => {
      old = true;
    };
  }, [path]);
  const t = treeOf(nodes);
  const sum = (k: "added" | "cut" | "comments") => f?.scenes.reduce((a, s) => a + s[k], 0) ?? 0;
  const go = async () => {
    setBusy(true);
    const ok = await change(() => ipc.returnedApply(path));
    setBusy(false);
    if (!ok) return;
    close();
    set({ panel: "remarks" });
    if (f?.scenes[0]) goTo(f.scenes[0].id, "start");
    say({
      tone: "good",
      text: `Changes put into ${plural(f?.scenes.length ?? 0, "scene")}. Nothing counts until you accept it.`,
      hint: "Each scene has a snapshot from before.",
    });
  };
  return (
    <Dialog
      title="Take in an editor’s copy"
      text="Send your manuscript out as a Word file. When it comes back, every change lands in the scene it belongs to, for you to accept or decline."
      width={680}
      onClose={close}
      footer={
        <>
          <Button onClick={close}>Cancel</Button>
          <Button tone="main" busy={busy} disabled={!f?.scenes.length} onClick={() => void go()}>
            Put the changes in
          </Button>
        </>
      }
    >
      <div className="flex min-h-64 flex-col gap-3.5 pb-1">
        <div className="flex items-center gap-3">
          <Button
            data-first
            icon={FileText}
            onClick={() => void pickFile("Choose the editor’s copy", [{ name: "Word", extensions: ["docx"] }]).then((p) => p && setPath(p))}
          >
            Choose the Word file
          </Button>
          {path && (
            <span className="min-w-0 flex-1 truncate text-ink-2" title={path}>
              {path.split(/[\\/]/).at(-1)}
            </span>
          )}
        </div>
        {!path && (
          <p className="max-w-prose py-6 text-ink-2">
            It works with or without tracked changes, and with a part of the book. Comments come along. What you have rewritten since you
            sent it stays as you wrote it. You see what would change before anything does.
          </p>
        )}
        {path && !f && !error && (
          <p className="flex flex-1 items-center justify-center gap-2 text-ink-2">
            <CircleNotch size={16} className="animate-spin" />
            Comparing it with your book
          </p>
        )}
        {error && (
          <p className="border-l-[3px] border-russet py-1 pl-3 [overflow-wrap:anywhere]">
            {error.message} <span className="text-ink-2">{error.hint}</span>
          </p>
        )}
        {f && !f.scenes.length && <p className="py-6">This copy says the same as your book. There is nothing to take in.</p>}
        {f && f.scenes.length > 0 && (
          <>
            <p className="num">
              {plural(sum("added"), "word")} added, {num(sum("cut"))} struck out and {plural(sum("comments"), "comment")}, in{" "}
              {plural(f.scenes.length, "scene")}.
            </p>
            <ul className="h-52 overflow-y-auto border border-line bg-page" aria-label="Scenes with changes">
              {f.scenes.map((s) => {
                const n = nodes.get(s.id);
                const c = t.chapterOf(s.id);
                return (
                  <li key={s.id} className="flex h-8 items-center gap-3 border-b border-line/60 px-3 last:border-0">
                    <span className="min-w-0 flex-1 truncate font-serif">
                      {n ? nameOf(n, t) : ""}
                      {c && <span className="ml-2 font-sans text-sm text-ink-2">{nameOf(c, t)}</span>}
                    </span>
                    <span className="num w-14 text-right text-sm text-(--c-fern)">{s.added ? `+${num(s.added)}` : ""}</span>
                    <span className="num w-14 text-right text-sm text-russet">{s.cut ? `−${num(s.cut)}` : ""}</span>
                    <span className="num w-24 text-right text-sm text-ink-2">{s.comments ? plural(s.comments, "comment") : ""}</span>
                  </li>
                );
              })}
            </ul>
            {f.missing.length > 0 && (
              <p className="border-l-[3px] border-flame pl-3 text-ink-2">
                {plural(f.missing.length, "scene")} {f.missing.length === 1 ? "is" : "are"} not in this file and will be left alone.
              </p>
            )}
            {f.both > 0 && (
              <p className="border-l-[3px] border-flame pl-3 text-ink-2">
                You and your editor both changed {plural(f.both, "paragraph")}. There the marks compare your present words with the
                editor’s.
              </p>
            )}
          </>
        )}
      </div>
    </Dialog>
  );
}
