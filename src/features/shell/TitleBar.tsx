// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { CaretDown } from "@phosphor-icons/react";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import clsx from "clsx";
import { useEffect, useState } from "react";
import { openBook, quit, show } from "@/app/actions";
import { keysOf, run } from "@/app/commands";
import { get, openDialog, useApp, type View } from "@/app/store";
import { Tip } from "@/components/ui/controls";
import { Mark } from "@/components/ui/marks";
import { type Entry, Menu } from "@/components/ui/overlays";
import { isMac, keyText } from "@/lib/system";

const cmd = (id: string, label: string): Entry => ({ label, keys: keysOf(id), run: () => run(id) });

function mainMenu(): Entry[] {
  const s = get();
  const others = (s.boot?.recents ?? []).filter((r) => !r.missing && r.path !== s.project?.path).slice(0, 5);
  const book: Entry[] = s.project
    ? [
        cmd("details", "Book details…"),
        cmd("goals", "Goals and deadline…"),
        cmd("returned", "Take in an editor’s copy…"),
        cmd("backups", "Backups…"),
        cmd("snapshot-all", "Snapshot of every scene…"),
        cmd("print", "Print the manuscript…"),
        "-",
        cmd("close-book", "Close the book"),
        "-",
      ]
    : [];
  return [
    cmd("new-book", "New book…"),
    cmd("open", "Open a book…"),
    cmd("import", "Import a manuscript…"),
    "-",
    ...(others.length
      ? [{ head: "Open again" }, ...others.map((r) => ({ label: r.title, run: () => void openBook(r.path, r.uid, r.title) })), "-" as const]
      : []),
    ...book,
    cmd("palette", "Search commands"),
    cmd("shortcuts", "Keyboard shortcuts"),
    cmd("settings", "Settings"),
    "-",
    { label: isMac ? "Quit Quillstead" : "Exit", keys: keyText(isMac ? "Ctrl+Q" : "Alt+F4"), run: () => void quit() },
  ];
}

const VIEWS: [View, string][] = [
  ["write", "Write"],
  ["cards", "Corkboard"],
  ["outline", "Outline"],
  ["cast", "Cast"],
  ["continuity", "Continuity"],
  ["record", "Record"],
  ["book", "Make the book"],
];

const win = getCurrentWindow();
const control = "grid h-full w-[46px] place-items-center transition-colors duration-100 focus-visible:-outline-offset-2";

function Controls() {
  const [max, setMax] = useState(false);
  const [hot, setHot] = useState(false);
  useEffect(() => {
    const read = () => void win.isMaximized().then(setMax);
    read();
    window.addEventListener("resize", read);
    // Windows owns the pointer over this button, so it can offer its snap layouts.
    const off = listen<boolean>("maximise-hover", (e) => setHot(e.payload));
    return () => {
      window.removeEventListener("resize", read);
      void off.then((f) => f());
    };
  }, []);
  return (
    <div className="flex h-full shrink-0">
      <button
        type="button"
        aria-label="Minimise"
        className={clsx(control, "hover:bg-hover active:bg-press")}
        onClick={() => void win.minimize()}
      >
        <svg width="10" height="10" aria-hidden="true">
          <path d="M0 5.5h10" stroke="currentColor" />
        </svg>
      </button>
      <button
        type="button"
        data-hot={hot || undefined}
        aria-label={max ? "Restore" : "Maximise"}
        className={clsx(control, "hover:bg-hover active:bg-press data-hot:bg-hover")}
        onClick={() => void win.toggleMaximize()}
      >
        <svg width="10" height="10" fill="none" stroke="currentColor" aria-hidden="true">
          {max ? <path d="M2.5 2.5v-2h7v7h-2M.5 2.5h7v7h-7z" /> : <path d="M.5.5h9v9h-9z" />}
        </svg>
      </button>
      <button
        type="button"
        aria-label="Close"
        className={clsx(control, "hover:bg-[#b3361f] hover:text-white active:bg-[#97301c] active:text-white")}
        onClick={() => void quit()}
      >
        <svg width="10" height="10" aria-hidden="true">
          <path d="M0 0l10 10M10 0L0 10" stroke="currentColor" />
        </svg>
      </button>
    </div>
  );
}

export function TitleBar() {
  const title = useApp((s) => s.book?.title);
  const view = useApp((s) => s.view);
  return (
    <header // macOS draws its own three buttons in the left corner.
      className={clsx("tools relative z-20 flex h-10 shrink-0 items-center bg-shelf", isMac && "pl-[76px]")}
      data-tauri-drag-region
    >
      <Menu items={mainMenu}>
        <button
          type="button"
          aria-label="Main menu"
          className="flex h-full shrink-0 items-center gap-1.5 pr-2 pl-3 transition-colors hover:bg-hover data-popup-open:bg-press focus-visible:-outline-offset-2"
        >
          <Mark />
          <CaretDown size={11} className="text-ink-2" />
        </button>
      </Menu>
      {title !== undefined && (
        <>
          <Tip label="Book details">
            <button
              type="button"
              onClick={() => openDialog({ type: "details" })}
              className="ml-1 h-7 min-w-0 max-w-64 shrink truncate rounded px-2 font-serif text-lg hover:bg-hover"
            >
              {title}
            </button>
          </Tip>
          <nav aria-label="Views" className="ml-3 flex h-full shrink-0 items-stretch">
            {VIEWS.map(([v, l], i) => (
              <Tip key={v} label={v === "cast" ? "Characters, places and threads" : l} keys={keyText(`Ctrl+${i + 1}`)}>
                <button
                  type="button"
                  aria-current={view === v ? "page" : undefined}
                  onClick={() => show(v)}
                  className={clsx(
                    "relative px-3 whitespace-nowrap transition-colors focus-visible:-outline-offset-2",
                    view === v ? "bg-wall font-medium" : "text-ink-2 hover:bg-hover hover:text-ink",
                  )}
                >
                  {l}
                  {view === v && <span className="absolute inset-x-0 top-0 h-0.5 bg-flame" />}
                </button>
              </Tip>
            ))}
          </nav>
        </>
      )}
      <div className="h-full min-w-6 flex-1" data-tauri-drag-region />
      {!isMac && <Controls />}
    </header>
  );
}
