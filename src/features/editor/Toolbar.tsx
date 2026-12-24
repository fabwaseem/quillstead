// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import {
  ArrowsInLineVertical,
  ArrowsOutSimple,
  ChatCircle,
  Lamp,
  ListPlus,
  MagnifyingGlass,
  PencilLine,
  Quotes,
  SidebarSimple,
  SpeakerHigh,
  TextAlignCenter,
  TextB,
  TextItalic,
  TextUnderline,
} from "@phosphor-icons/react";
import { keysOf, run } from "@/app/commands";
import { set, useApp } from "@/app/store";
import { IconButton, Segments, Tip } from "@/components/ui/controls";
import { Menu } from "@/components/ui/overlays";
import { useVoice } from "@/features/voice/voice";
import { hasVoice } from "@/lib/system";
import { marksOn } from "./keys";
import { useNow } from "./now";

const Rule = () => <span className="mx-1.5 h-4 w-px shrink-0 bg-line" />;

export function Toolbar() {
  const view = useNow((s) => s.view);
  useNow((s) => s.tick);
  const scope = useApp((s) => s.scope);
  const p = useApp((s) => s.prefs);
  const suggest = useApp((s) => s.suggest);
  const binder = useApp((s) => s.binder);
  const panel = useApp((s) => s.panel);
  const find = useApp((s) => s.find);
  const voice = useVoice((s) => s.state);
  const live = view && !view.isDestroyed ? view : null;
  const on = live ? marksOn(live.state) : new Set<string>();
  const block = live?.state.selection.$from.parent;
  const quoted = live ? live.state.selection.$from.depth > 1 : false;
  const b = (id: string, label: string, icon: Parameters<typeof IconButton>[0]["icon"], active: boolean, needs = true) => (
    <IconButton
      icon={icon}
      label={label}
      keys={keysOf(id)}
      on={active}
      disabled={needs && !live}
      // Keep the caret where it is.
      onMouseDown={(e) => e.preventDefault()}
      onClick={() => run(id)}
    />
  );
  return (
    <div
      role="toolbar"
      aria-label="Writing tools"
      className="tools flex min-h-[42px] shrink-0 flex-wrap items-center gap-0.5 border-b border-line px-2 py-[5px]"
    >
      {b("binder", binder ? "Hide the binder" : "Show the binder", SidebarSimple, binder, false)}
      <Rule />
      {b("italic", "Italic", TextItalic, on.has("em"))}
      {b("bold", "Bold", TextB, on.has("strong"))}
      {b("underline", "Underline", TextUnderline, on.has("underline"))}
      <Tip label="Small capitals" keys={keysOf("caps")}>
        <button
          type="button"
          aria-label="Small capitals"
          aria-pressed={on.has("caps")}
          disabled={!live}
          onMouseDown={(e) => e.preventDefault()}
          onClick={() => run("caps")}
          className={`h-[30px] w-[30px] shrink-0 rounded font-serif text-base disabled:opacity-35 ${on.has("caps") ? "bg-moss-soft text-ink" : "text-ink-2 hover:bg-hover hover:text-ink"}`}
        >
          <span className="before:content-['Aʙ']" />
        </button>
      </Tip>
      <Rule />
      {b("centre", "Centre", TextAlignCenter, block?.attrs.align === "center")}
      {b("quote", "Quotation or letter", Quotes, quoted)}
      <Menu
        items={() => [
          { label: "Subheading", keys: keysOf("heading"), run: () => run("heading"), off: !live },
          { label: "Align right", run: () => run("right"), off: !live },
          { label: "Strikethrough", keys: keysOf("strike"), run: () => run("strike"), off: !live },
          "-",
          { label: "Scene break", run: () => run("break"), off: !live },
          { label: "Footnote", keys: keysOf("footnote"), run: () => run("footnote"), off: !live },
          "-",
          { label: "Split the scene here", keys: keysOf("split"), run: () => run("split"), off: !live },
        ]}
      >
        <IconButton icon={ListPlus} label="Insert and more" />
      </Menu>
      <Rule />
      {b("remark", "Comment", ChatCircle, on.has("comment"))}
      {b("suggest", "Revision marks", PencilLine, suggest, false)}
      <div className="ml-auto flex items-center gap-0.5">
        <Segments
          label="How much to show"
          value={scope}
          options={[
            ["scene", "Scene"],
            ["chapter", "Chapter"],
            ["all", "Book"],
          ]}
          onValue={(v) => set({ scope: v })}
        />
        <Rule />
        {b("typewriter", "Typewriter scrolling", ArrowsInLineVertical, p.typewriter, false)}
        {b("one-paragraph", "Light only the current paragraph", Lamp, p.focusPara, false)}
        {hasVoice && b("read", voice === "off" ? "Read aloud" : "Stop reading", SpeakerHigh, voice !== "off", false)}
        {b("find", "Find in the book", MagnifyingGlass, find, false)}
        {b("focus", "Focus mode", ArrowsOutSimple, false, false)}
        <IconButton
          icon={SidebarSimple}
          flip
          label={panel ? "Hide the side panel" : "Show the side panel"}
          keys={keysOf("panel")}
          on={!!panel}
          onClick={() => run("panel")}
        />
      </div>
    </div>
  );
}
