// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { CircleNotch } from "@phosphor-icons/react";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { type PointerEvent, type ReactNode, useEffect, useState } from "react";
import { Binder } from "@/features/binder/Binder";
import { Cards } from "@/features/cards/Cards";
import { Outline } from "@/features/cards/Outline";
import { Cast } from "@/features/cast/Cast";
import { Continuity } from "@/features/continuity/Continuity";
import { allSheets, unsaved } from "@/features/editor/desk";
import { lookAfresh } from "@/features/editor/look";
import { Manuscript } from "@/features/editor/Manuscript";
import { awake } from "@/features/editor/SceneEditor";
import { TextMenu } from "@/features/editor/TextMenu";
import { Toolbar } from "@/features/editor/Toolbar";
import { FindBar } from "@/features/find/FindBar";
import { Home } from "@/features/home/Home";
import { Inspector } from "@/features/inspector/Inspector";
import { BookView } from "@/features/making/BookView";
import { Record } from "@/features/record/Record";
import { Dialogs } from "@/features/shell/Dialogs";
import { Notes } from "@/features/shell/Notes";
import { Palette } from "@/features/shell/Palette";
import { Status } from "@/features/shell/Status";
import { TitleBar } from "@/features/shell/TitleBar";
import { VoiceBar } from "@/features/voice/VoiceBar";
import { ipc } from "@/lib/ipc";
import { openBook, quit } from "./actions";
import { onKey, toggleFocus } from "./commands";
import { attempt, type get, openDialog, readPrefs, say, set, useApp } from "./store";

const IMPORTS = /\.(docx|md|markdown|txt|rtf|scriv|scrivx)$/i;
/** A file from Explorer, dropped or double-clicked. */
function arrive(path: string) {
  if (/\.quillstead$/i.test(path)) void openBook(path);
  else if (IMPORTS.test(path)) openDialog({ type: "import", path });
  else say({ tone: "info", text: "Quillstead opens its own books and imports DOCX, Markdown, RTF, text and Scrivener files." });
}

function useBoot() {
  useEffect(() => {
    void attempt(ipc.boot()).then((boot) => {
      if (!boot) return;
      const layout = JSON.parse(boot.settings.layout ?? "{}") as Partial<{
        binder: boolean;
        panel: ReturnType<typeof get>["panel"];
        scope: ReturnType<typeof get>["scope"];
      }>;
      set({ boot, prefs: readPrefs(boot.settings), ...layout });
      const first = boot.waiting[0];
      if (first) arrive(first);
      // Not from an animation frame: a hidden window has none.
      setTimeout(
        () =>
          void getCurrentWindow()
            .show()
            .catch(() => {}),
        30,
      );
    });
    const offs = [
      listen<string[]>("open-files", (e) => e.payload[0] && arrive(e.payload[0])),
      listen<{ paths: string[] }>("tauri://drag-drop", (e) => e.payload.paths[0] && arrive(e.payload.paths[0])),
      getCurrentWindow().onCloseRequested((e) => {
        e.preventDefault();
        void quit();
      }),
    ];
    window.addEventListener("keydown", onKey, true);
    const wake = () => awake();
    window.addEventListener("pointermove", wake);
    window.addEventListener("pointerdown", wake);
    // The page's own right-click menu offers Reload, which a writing program must not.
    const menu = (e: Event) => e.preventDefault();
    window.addEventListener("contextmenu", menu);
    const off = useApp.subscribe((s, was) => {
      if (s.binder !== was.binder || s.panel !== was.panel || s.scope !== was.scope)
        void ipc.settingSet("layout", JSON.stringify({ binder: s.binder, panel: s.panel, scope: s.scope })).catch(() => {});
      if (
        s.prefs !== was.prefs &&
        (s.prefs.spell !== was.prefs.spell || s.prefs.lang !== was.prefs.lang || s.prefs.mentions !== was.prefs.mentions)
      )
        refresh();
      if (s.words !== was.words || s.cast !== was.cast) refresh();
    });
    const refresh = () => lookAfresh([...allSheets()].flatMap((x) => (x.view ? [x.view] : [])));
    return () => {
      for (const o of offs) void o.then((f) => f());
      off();
      window.removeEventListener("keydown", onKey, true);
      window.removeEventListener("pointermove", wake);
      window.removeEventListener("pointerdown", wake);
      window.removeEventListener("contextmenu", menu);
    };
  }, []);
}

function useTheme() {
  const theme = useApp((s) => s.prefs.theme);
  useEffect(() => {
    const m = window.matchMedia("(prefers-color-scheme: dark)");
    const put = () => {
      document.documentElement.dataset.theme = theme === "system" ? (m.matches ? "dark" : "light") : theme;
    };
    put();
    m.addEventListener("change", put);
    return () => m.removeEventListener("change", put);
  }, [theme]);
}

/** A copy of the whole book every so often while it is being written. */
function useBackups() {
  const uid = useApp((s) => s.project?.uid);
  const every = useApp((s) => s.prefs.backupMinutes);
  useEffect(() => {
    if (!uid || !every) return;
    const t = setInterval(() => {
      if (!unsaved()) void attempt(ipc.backupNow("timer"));
    }, every * 60_000);
    return () => clearInterval(t);
  }, [uid, every]);
}

function Side({
  side,
  name,
  initial,
  min,
  max,
  children,
}: {
  side: "left" | "right";
  name: string;
  initial: number;
  min: number;
  max: number;
  children: ReactNode;
}) {
  const saved = Number(useApp.getState().boot?.settings[`width.${name}`]);
  const [w, setW] = useState(saved >= min && saved <= max ? saved : initial);
  const keep = (n: number) => void ipc.settingSet(`width.${name}`, String(n)).catch(() => {});
  const down = (e: PointerEvent<HTMLElement>) => {
    const from = e.clientX;
    const el = e.currentTarget;
    el.setPointerCapture(e.pointerId);
    let now = w;
    const move = (m: globalThis.PointerEvent) => {
      now = Math.max(min, Math.min(max, w + (m.clientX - from) * (side === "left" ? 1 : -1)));
      setW(now);
    };
    const up = () => {
      el.removeEventListener("pointermove", move);
      keep(now);
    };
    el.addEventListener("pointermove", move);
    el.addEventListener("pointerup", up, { once: true });
  };
  return (
    <div className="relative h-full shrink-0" style={{ width: `min(${w}px, 34vw)` }}>
      {children}
      <div
        role="separator"
        aria-orientation="vertical"
        aria-label={`Width of the ${name}`}
        aria-valuenow={w}
        aria-valuemin={min}
        aria-valuemax={max}
        tabIndex={0}
        onPointerDown={down}
        onKeyDown={(e) => {
          const d = e.key === "ArrowLeft" ? -16 : e.key === "ArrowRight" ? 16 : 0;
          if (!d) return;
          const n = Math.max(min, Math.min(max, w + (side === "left" ? d : -d)));
          setW(n);
          keep(n);
        }}
        className={`absolute inset-y-0 z-10 w-1.5 cursor-col-resize transition-colors hover:bg-candle/50 focus-visible:bg-candle ${side === "left" ? "-right-0.5" : "-left-0.5"}`}
      />
    </div>
  );
}

function Desk() {
  const view = useApp((s) => s.view);
  const focus = useApp((s) => s.focus);
  const binder = useApp((s) => s.binder);
  const panel = useApp((s) => s.panel);
  const find = useApp((s) => s.find);
  const pages = view === "write" || view === "cards" || view === "outline";
  return (
    <div className="flex min-h-0 flex-1">
      {pages && binder && !focus && (
        <Side side="left" name="binder" initial={272} min={210} max={460}>
          <Binder />
        </Side>
      )}
      <main className="flex min-w-0 flex-1 flex-col">
        {view === "write" && (
          <>
            {!focus && <Toolbar />}
            {find && !focus && <FindBar />}
            <div className="relative min-h-0 flex-1">
              <TextMenu>
                <Manuscript />
              </TextMenu>
              {focus && (
                <button
                  type="button"
                  onClick={() => toggleFocus(false)}
                  className="tools absolute top-3 right-4 h-7 rounded px-2.5 text-sm text-ink-2 hover:bg-hover"
                >
                  Leave focus mode (Esc)
                </button>
              )}
            </div>
            <VoiceBar />
          </>
        )}
        {view === "cards" && <Cards />}
        {view === "outline" && <Outline />}
        {view === "cast" && <Cast />}
        {view === "continuity" && <Continuity />}
        {view === "record" && <Record />}
        {view === "book" && <BookView />}
      </main>
      {pages && panel && !focus && (
        <Side side="right" name="panel" initial={300} min={250} max={480}>
          <Inspector tab={panel} />
        </Side>
      )}
    </div>
  );
}

export function App() {
  useBoot();
  useTheme();
  useBackups();
  const boot = useApp((s) => s.boot);
  const open = useApp((s) => !!s.project);
  const turn = useApp((s) => s.project?.turn);
  const focus = useApp((s) => s.focus);
  const busy = useApp((s) => s.busy);
  const title = useApp((s) => s.book?.title);
  useEffect(() => {
    void getCurrentWindow()
      .setTitle(title ? `${title} - Quillstead` : "Quillstead")
      .catch(() => {});
  }, [title]);
  if (!boot) return <div className="h-full bg-wall" data-tauri-drag-region />;
  return (
    <div className="flex h-full flex-col bg-wall">
      {!focus && <TitleBar />}
      {busy && (
        <div role="status" className="flex h-8 shrink-0 items-center justify-center gap-2 border-b border-line bg-candle-soft">
          <CircleNotch size={15} className="animate-spin" />
          {busy}
        </div>
      )}
      {open ? <Desk key={turn} /> : <Home />}
      <Notes />
      {open && !focus && <Status />}
      <Dialogs />
      <Palette />
    </div>
  );
}
