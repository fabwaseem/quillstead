// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import clsx from "clsx";
import { useEffect, useState } from "react";
import { saveAll } from "@/app/actions";
import { attempt, openDialog, say, set, useApp } from "@/app/store";
import { Button, Segments, TextField } from "@/components/ui/controls";
import { Dialog } from "@/components/ui/overlays";
import { type DiffPiece, ipc } from "@/lib/ipc";
import { countWords, plural } from "@/lib/words";

const close = () => openDialog(null);

/** Reads like an edited page: what went is struck, what came is underlined, long unchanged runs fold away. */
export function Compare({ id, other, title }: { id: number; other: number | null; title: string }) {
  const here = useApp((s) => (s.here === null ? undefined : s.nodes.get(s.here)?.title));
  const [d, setD] = useState<DiffPiece[] | null>(null);
  const [all, setAll] = useState<"changes" | "all">("changes");
  useEffect(() => {
    void attempt(ipc.snapshotCompare(id, other)).then((x) => x && setD(x));
  }, [id, other]);
  const count = (k: "add" | "cut") =>
    (d ?? []).reduce((a, p) => a + p.bits.filter((b) => b.k === k).reduce((n, b) => n + countWords(b.t), 0), 0);
  const rows: (DiffPiece | number)[] = [];
  d?.forEach((p, i) => {
    const near =
      all === "all" || p.k !== "same" || (d[i - 1]?.k !== undefined && d[i - 1]!.k !== "same") || (d[i + 1] && d[i + 1]!.k !== "same");
    if (near) rows.push(p);
    else if (typeof rows.at(-1) === "number") rows[rows.length - 1] = (rows.at(-1) as number) + 1;
    else rows.push(1);
  });
  const same = d?.every((p) => p.k === "same");
  return (
    <Dialog
      tall
      title={here ? `${here}: then and now` : "Then and now"}
      text={`${title}, compared with the scene as it is.`}
      width={760}
      onClose={close}
      footer={<Button onClick={close}>Close</Button>}
    >
      {d && (
        <>
          <div className="sticky -top-2 z-10 -mx-1 mb-3 flex items-center gap-4 border-b border-line bg-raised px-1 py-2">
            <span className="text-(--c-fern) underline decoration-[1.5px] underline-offset-3">{plural(count("add"), "word")} added</span>
            <span className="text-russet line-through">{plural(count("cut"), "word")} taken out</span>
            <span className="flex-1" />
            <Segments
              label="Show"
              value={all}
              options={[
                ["changes", "Changes"],
                ["all", "Whole scene"],
              ]}
              onValue={setAll}
            />
          </div>
          {same && <p className="py-10 text-center text-ink-2">Nothing has changed since this snapshot.</p>}
          <div className="mx-auto max-w-[62ch] pb-6 font-serif text-lg leading-[1.6]">
            {rows.map((p, i) =>
              typeof p === "number" ? (
                <p key={`gap${i}`} className="my-2 text-center font-sans text-sm text-ink-2">
                  {plural(p, "unchanged paragraph")}
                </p>
              ) : (
                <p
                  key={`p${i}`}
                  className={clsx(
                    "mb-2.5",
                    p.k === "same" ? "text-ink-2" : "border-l-[3px] pl-3 -ml-[15px]",
                    p.k === "add" ? "border-(--c-fern)" : p.k === "cut" ? "border-russet" : "border-flame",
                  )}
                >
                  {p.bits.map((b, j) =>
                    b.k === "add" ? (
                      <ins key={j} className="text-(--c-fern) decoration-[1.5px] underline-offset-3">
                        {b.t}
                      </ins>
                    ) : b.k === "cut" ? (
                      <del key={j} className="text-russet">
                        {b.t}
                      </del>
                    ) : (
                      <span key={j}>{b.t}</span>
                    ),
                  )}
                </p>
              ),
            )}
          </div>
        </>
      )}
    </Dialog>
  );
}

export function SnapshotAll() {
  const [name, setName] = useState("");
  const go = async () => {
    close();
    if (!(await saveAll())) return;
    const n = await attempt(ipc.snapshotAll(name));
    if (n !== undefined) say({ tone: "good", text: `${plural(n, "scene")} kept as they are now.` });
    set({ snapStamp: Date.now() });
  };
  return (
    <Dialog
      title="Snapshot of every scene"
      text="Good to have before a new draft. Each scene can then be compared or restored by itself."
      onClose={close}
      footer={
        <>
          <Button onClick={close}>Cancel</Button>
          <Button tone="main" onClick={() => void go()}>
            Take snapshots
          </Button>
        </>
      }
    >
      <form
        onSubmit={(e) => {
          e.preventDefault();
          void go();
        }}
      >
        <TextField data-first label="Name" value={name} onValue={setName} placeholder="Second draft" />
      </form>
    </Dialog>
  );
}
