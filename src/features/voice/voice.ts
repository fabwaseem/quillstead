// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import type { EditorView } from "prosemirror-view";
import { create } from "zustand";
import { goTo } from "@/app/actions";
import { fail, get, say } from "@/app/store";
import { blockText } from "@/features/editor/look";
import { getScroller, nowView, useNow } from "@/features/editor/now";
import { paint } from "@/features/editor/paint";
import { ipc } from "@/lib/ipc";
import { treeOf } from "@/lib/tree";

/** Reads from the caret to the end of the book, one paragraph at a time, with the word lit. */
export const useVoice = create<{ state: "off" | "loading" | "reading" | "paused"; error?: string }>(() => ({ state: "off" }));

let audio: HTMLAudioElement | null = null;
let turn = 0;
let painted: EditorView | null = null;

export function stopReading() {
  turn++;
  audio?.pause();
  if (audio) URL.revokeObjectURL(audio.src);
  audio = null;
  if (painted) paint(painted, "voice", []);
  painted = null;
  useVoice.setState({ state: "off" });
}
export function pauseReading() {
  if (!audio) return;
  if (audio.paused) {
    void audio.play();
    useVoice.setState({ state: "reading" });
  } else {
    audio.pause();
    useVoice.setState({ state: "paused" });
  }
}

export async function readAloud() {
  if (useVoice.getState().state !== "off") return stopReading();
  if (get().view !== "write") return void say({ tone: "info", text: "Reading aloud starts from the caret in the Write view." });
  let view = nowView();
  const here = get().here;
  if (!view && here !== null) view = await arrive(here, "start");
  if (!view) return;
  const mine = ++turn;
  useVoice.setState({ state: "loading" });
  try {
    let from = view.state.selection.from;
    let id = useNow.getState().id;
    while (mine === turn && view) {
      const blocks: { pos: number; text: string }[] = [];
      view.state.doc.descendants((n, pos) => {
        if (n.isTextblock && pos + n.nodeSize > from && n.textContent.trim()) blocks.push({ pos, text: blockText(n) });
        return !n.isTextblock;
      });
      let next = blocks[0] ? fetch_(blocks[0], from) : null;
      for (let i = 0; i < blocks.length && mine === turn; i++) {
        const b = blocks[i]!;
        const made = next!;
        // Ask for the next paragraph while this one plays, so there is no gap.
        const after = blocks[i + 1];
        const got = await made;
        if (mine !== turn) return;
        next = after ? fetch_(after, 0) : null;
        next?.catch(() => {});
        await play(view, b.pos, got, mine);
      }
      if (mine !== turn) return;
      const t = treeOf(get().nodes);
      const at = t.scenes.findIndex((n) => n.id === id);
      const following = at < 0 ? undefined : t.scenes[at + 1];
      if (!following) break;
      if (painted) paint(painted, "voice", []);
      id = following.id;
      from = 0;
      view = await arrive(following.id, "start");
    }
  } catch (e) {
    if (mine === turn) fail(e);
  }
  if (mine === turn) stopReading();
}

function fetch_(b: { pos: number; text: string }, from: number) {
  // Begin with the sentence the caret is in, not in the middle of it.
  const cut = Math.max(0, from - b.pos - 1);
  const back = Math.max(0, ...[...b.text.slice(0, cut).matchAll(/[.!?…]["”’]?\s+/g)].map((m) => m.index + m[0].length));
  const { voice, rate } = get().prefs;
  return ipc.speak(voice, rate, b.text.slice(back)).then((s) => ({ ...s, off: back }));
}

function arrive(id: number, at: "start"): Promise<EditorView | null> {
  return new Promise((done) => {
    const t = setTimeout(() => done(null), 4000);
    goTo(id, at, (v) => {
      clearTimeout(t);
      done(v);
    });
  });
}

function play(view: EditorView, pos: number, s: Awaited<ReturnType<typeof fetch_>>, mine: number) {
  return new Promise<void>((done) => {
    const a = new Audio(URL.createObjectURL(s.wav));
    audio = a;
    let beat = -1;
    const frame = () => {
      if (audio !== a || mine !== turn) return done();
      const ms = a.currentTime * 1000;
      let i = beat;
      while (i + 1 < s.beats.length && s.beats[i + 1]!.ms <= ms) i++;
      if (i !== beat && i >= 0) {
        beat = i;
        const b = s.beats[i]!;
        const from = pos + 1 + s.off + b.at;
        if (!view.isDestroyed && from + b.len <= view.state.doc.content.size) {
          paint(view, "voice", [{ from, to: from + b.len, class: "p-voice" }]);
          painted = view;
          follow(view, from);
        }
      }
      if (!a.ended) requestAnimationFrame(frame);
    };
    const end = () => {
      URL.revokeObjectURL(a.src);
      done();
    };
    a.onended = end;
    a.onerror = end;
    a.play().then(() => {
      if (mine !== turn) return;
      useVoice.setState({ state: "reading" });
      requestAnimationFrame(frame);
    }, end);
  });
}
function follow(view: EditorView, pos: number) {
  const box = getScroller()?.getBoundingClientRect();
  if (!box) return;
  const c = view.coordsAtPos(pos);
  if (c.bottom > box.bottom - 120 || c.top < box.top + 40)
    getScroller()?.scrollBy({ top: c.top - box.top - box.height * 0.35, behavior: "smooth" });
}
