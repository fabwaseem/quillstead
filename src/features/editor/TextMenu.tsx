// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import type { EditorView } from "prosemirror-view";
import { type ReactNode, useState } from "react";
import { goTo, splitHere } from "@/app/actions";
import { addRemark, keysOf, run } from "@/app/commands";
import { attempt, get, say, set } from "@/app/store";
import { Context, type Entry } from "@/components/ui/overlays";
import { readAloud } from "@/features/voice/voice";
import { ipc } from "@/lib/ipc";
import { keyText } from "@/lib/system";
import { allSheets } from "./desk";
import { strokesAt } from "./paint";

interface Target {
  view: EditorView;
  word: { from: number; to: number; text: string } | null;
  suggestions: string[] | null;
  entity: number | null;
}

export async function learn(word: string) {
  const words = [...new Set([...get().words, word])].sort((a, b) => a.localeCompare(b));
  set({ words });
  await attempt(ipc.metaSet("words", words));
}

async function paste(view: EditorView, plain: boolean) {
  view.focus();
  try {
    const items = plain ? [] : await navigator.clipboard.read();
    const html = items.find((i) => i.types.includes("text/html"));
    if (html) return void view.pasteHTML(await (await html.getType("text/html")).text());
    view.pasteText(await navigator.clipboard.readText());
  } catch {
    say({ tone: "info", text: `The clipboard could not be read. Press ${keyText("Ctrl+V")} in the text instead.` });
  }
}

export function TextMenu({ children }: { children: ReactNode }) {
  const [t, setT] = useState<Target | null>(null);
  const items = (): Entry[] => {
    if (!t || t.view.isDestroyed)
      return [
        { label: "New scene", keys: keysOf("new-scene"), run: () => run("new-scene") },
        { label: "Find in the book", keys: keysOf("find"), run: () => run("find") },
      ];
    const { view, word } = t;
    const some = !view.state.selection.empty;
    const e = t.entity === null ? undefined : get().cast.find((c) => c.id === t.entity);
    const fix = (s: string) => {
      if (!word) return;
      const marks = view.state.doc.resolve(word.from + 1).marks();
      view.dispatch(view.state.tr.replaceWith(word.from, word.to, view.state.schema.text(s, marks)));
      view.focus();
    };
    return [
      ...(word
        ? ([
            ...(t.suggestions === null
              ? [{ head: "Looking it up" }]
              : t.suggestions.length
                ? t.suggestions.map((s) => ({ label: s, run: () => fix(s) }))
                : [{ head: "No suggestions" }]),
            { label: `Add “${word.text}” to this book's words`, run: () => void learn(word.text) },
            "-",
          ] as Entry[])
        : []),
      ...(e
        ? ([
            {
              label: `Open ${e.name}`,
              run: () => {
                set({ view: "cast", castOpen: e.id });
              },
            },
            "-",
          ] as Entry[])
        : []),
      {
        label: "Cut",
        keys: keyText("Ctrl+X"),
        off: !some,
        run: () => {
          view.focus();
          document.execCommand("cut");
        },
      },
      {
        label: "Copy",
        keys: keyText("Ctrl+C"),
        off: !some,
        run: () => {
          view.focus();
          document.execCommand("copy");
        },
      },
      { label: "Paste", keys: keyText("Ctrl+V"), run: () => void paste(view, false) },
      { label: "Paste without formatting", keys: keyText("Ctrl+Shift+V"), run: () => void paste(view, true) },
      "-",
      { label: "Comment", keys: keysOf("remark"), run: addRemark },
      { label: "Footnote", keys: keysOf("footnote"), run: () => run("footnote") },
      { label: "Split the scene here", keys: keysOf("split"), run: () => void splitHere() },
      "-",
      { label: "Read aloud from here", keys: keysOf("read"), run: () => void readAloud() },
    ];
  };
  return (
    <Context
      items={items}
      render={
        <div
          className="h-full"
          onContextMenuCapture={(e) => {
            const el = e.target as HTMLElement;
            const dom = el.closest?.(".ProseMirror");
            const view = dom && [...allSheets()].find((s) => s.view?.dom === dom)?.view;
            if (!view) return setT(null);
            const pos = view.posAtCoords({ left: e.clientX, top: e.clientY })?.pos;
            if (pos === undefined) return setT(null);
            const { from, to } = view.state.selection;
            if (pos < from || pos > to) goTo([...allSheets()].find((s) => s.view === view)!.id, pos);
            const slip = strokesAt(view, "spell", pos)[0];
            const entity = Number(el.closest<HTMLElement>("[data-entity]")?.dataset.entity) || null;
            const word = slip ? { from: slip.from, to: slip.to, text: view.state.doc.textBetween(slip.from, slip.to) } : null;
            setT({ view, word, suggestions: null, entity });
            if (word)
              void ipc.spellSuggest(get().prefs.lang, word.text).then(
                (s) => setT((x) => x && { ...x, suggestions: s.slice(0, 6) }),
                () => setT((x) => x && { ...x, suggestions: [] }),
              );
          }}
        />
      }
    >
      {children}
    </Context>
  );
}
