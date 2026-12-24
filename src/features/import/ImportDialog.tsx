// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { CircleNotch, FileText, FolderOpen } from "@phosphor-icons/react";
import clsx from "clsx";
import { useEffect, useState } from "react";
import { change, enterWith, pickFile, pickFolder, show } from "@/app/actions";
import { openDialog, say, useApp } from "@/app/store";
import { Button, Segments, TextField, Toggle } from "@/components/ui/controls";
import { Dialog } from "@/components/ui/overlays";
import { type AppError, type ImportPreview, ipc, isError } from "@/lib/ipc";
import { keyText } from "@/lib/system";
import { num, plural } from "@/lib/words";

const close = () => openDialog(null);

export function ImportDialog({ path: given, here }: { path?: string; here?: boolean }) {
  const open = useApp((s) => !!s.project);
  const current = useApp((s) => s.book?.title);
  const [path, setPath] = useState(given ?? "");
  const [opts, setOpts] = useState({ keepBreaks: false, smarten: true });
  const [p, setP] = useState<ImportPreview | null>(null);
  const [error, setError] = useState<AppError | null>(null);
  const [title, setTitle] = useState("");
  const [author, setAuthor] = useState("");
  const [into, setInto] = useState<"new" | "here">(here ? "here" : "new");
  useEffect(() => {
    if (!path) return;
    let old = false;
    setP(null);
    setError(null);
    ipc.importRead(path, opts).then(
      (x) => {
        if (old) return;
        setP(x);
        setTitle((t) => t || x.title);
        setAuthor((t) => t || x.author);
      },
      (e) => !old && isError(e) && setError(e),
    );
    return () => {
      old = true;
    };
  }, [path, opts]);
  const pick = (f: string | null) => {
    if (!f) return;
    setTitle("");
    setAuthor("");
    setPath(f);
  };
  const go = async () => {
    close();
    if (into === "here") {
      if (await change(() => ipc.importHere(path, opts)))
        say({ tone: "good", text: `${plural(p?.words ?? 0, "word")} brought into ${current}. Undo it with ${keyText("Ctrl+Alt+Z")}.` });
    } else if (await enterWith(() => ipc.importNew(path, opts, title, author), "Bringing the manuscript in"))
      say({
        tone: "good",
        text: `The manuscript is in, all ${num(p?.words ?? 0)} words. The file it came from was not changed.`,
        action: { label: "Look for slips", run: () => show("continuity") },
      });
  };
  const chapters = p?.outline.filter((o) => o.kind === "chapter").length ?? 0;
  const scenes = p?.outline.filter((o) => o.kind === "scene").length ?? 0;
  return (
    <Dialog
      title="Import a manuscript"
      text="Word, Markdown, RTF, plain text or a Scrivener project. The original is only read, never changed."
      width={680}
      onClose={close}
      footer={
        <>
          <Button onClick={close}>Cancel</Button>
          <Button tone="main" disabled={!p?.outline.length} onClick={() => void go()}>
            {into === "here" ? "Add to this book" : "Make a book of it"}
          </Button>
        </>
      }
    >
      <div className="flex flex-col gap-3.5 pb-1">
        <div className="flex flex-wrap items-center gap-2">
          <Button
            data-first
            icon={FileText}
            onClick={() =>
              void pickFile("Choose a manuscript", [
                { name: "Manuscripts", extensions: ["docx", "md", "markdown", "txt", "rtf", "scrivx"] },
              ]).then(pick)
            }
          >
            Choose a file
          </Button>
          <Button icon={FolderOpen} onClick={() => void pickFolder("Choose a Scrivener project folder").then(pick)}>
            Scrivener project folder
          </Button>
          {path && (
            <span className="min-w-0 flex-1 truncate text-ink-2" title={path}>
              {path.split(/[\\/]/).at(-1)}
            </span>
          )}
        </div>
        {!path && (
          <p className="py-6 text-center text-ink-2">
            Chapters are found by headings, by lines such as “Chapter 12”, or by page breaks. You see the result here before anything is
            made.
          </p>
        )}
        {path && !p && !error && (
          <p className="flex items-center justify-center gap-2 py-10 text-ink-2">
            <CircleNotch size={16} className="animate-spin" />
            Reading the manuscript
          </p>
        )}
        {error && (
          <p className="border-l-[3px] border-russet py-1 pl-3 [overflow-wrap:anywhere]">
            {error.message} <span className="text-ink-2">{error.hint}</span>
          </p>
        )}
        {p && (
          <>
            {open && (
              <Segments
                label="Where to"
                value={into}
                options={[
                  ["new", "A new book"],
                  ["here", `Add to ${current && current.length > 30 ? `${current.slice(0, 28)}…` : current}`],
                ]}
                onValue={setInto}
              />
            )}
            {into === "new" && (
              <div className="grid grid-cols-2 gap-4">
                <TextField label="Title" value={title} onValue={setTitle} />
                <TextField label="Author" value={author} onValue={setAuthor} />
              </div>
            )}
            <div>
              <p className="num mb-1">
                Found {plural(chapters, "chapter")}, {plural(scenes, "scene")} and {plural(p.words, "word")}.
              </p>
              <ul className="h-52 overflow-y-auto border border-line bg-page p-1.5" aria-label="What was found">
                {p.outline.slice(0, 1500).map((o, i) => (
                  <li
                    key={i}
                    className={clsx("flex h-[25px] items-center gap-3 pr-1", o.kind !== "scene" && "font-serif font-medium")}
                    style={{ paddingLeft: 6 + o.depth * 16 }}
                  >
                    <span className="min-w-0 flex-1 truncate">{o.title}</span>
                    <span className="num text-sm text-ink-2">{o.words ? num(o.words) : ""}</span>
                  </li>
                ))}
              </ul>
            </div>
            {p.warnings.map((w) => (
              <p key={w} className="border-l-[3px] border-flame pl-3 text-ink-2">
                {w}
              </p>
            ))}
            <Toggle
              label="Start a new scene at every break"
              hint="Breaks are lines such as *** or #."
              value={!opts.keepBreaks}
              onValue={(v) => setOpts({ ...opts, keepBreaks: !v })}
            />
            <Toggle
              label="Turn straight quotes and double hyphens into proper ones"
              value={opts.smarten}
              onValue={(smarten) => setOpts({ ...opts, smarten })}
            />
          </>
        )}
      </div>
    </Dialog>
  );
}
