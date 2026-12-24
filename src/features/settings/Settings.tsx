// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import clsx from "clsx";
import { type ReactNode, useEffect, useState } from "react";
import { pickFolder, saveAll } from "@/app/actions";
import { attempt, openDialog, setPref, useApp } from "@/app/store";
import { Button, Choice, Segments, Toggle } from "@/components/ui/controls";
import { Mark } from "@/components/ui/marks";
import { Dialog } from "@/components/ui/overlays";
import { FONT_NAMES } from "@/features/editor/Manuscript";
import { ipc } from "@/lib/ipc";
import { hasSpelling, hasVoice, systemName } from "@/lib/system";

const TABS = [
  ["look", "Appearance"],
  ["page", "The page"],
  ["typing", "Typing"],
  ["backups", "Backups"],
  ["data", "Your data"],
  ["about", "About"],
] as const;

const Rows = ({ children }: { children: ReactNode }) => <div className="flex flex-col gap-4">{children}</div>;
const Range = ({
  label,
  value,
  min,
  max,
  step,
  show,
  onValue,
}: {
  label: string;
  value: number;
  min: number;
  max: number;
  step: number;
  show: string;
  onValue: (n: number) => void;
}) => (
  <label className="flex flex-col gap-1">
    <span className="flex text-sm text-ink-2">
      <span className="flex-1">{label}</span>
      <span className="num">{show}</span>
    </span>
    <input
      type="range"
      min={min}
      max={max}
      step={step}
      value={value}
      onChange={(e) => onValue(Number(e.target.value))}
      className="h-5 w-full accent-(--moss)"
    />
  </label>
);

function langName(l: string) {
  try {
    return new Intl.DisplayNames(["en"], { type: "language" }).of(l) ?? l;
  } catch {
    return l;
  }
}

export function SettingsDialog({ tab: first }: { tab?: string }) {
  const [tab, setTab] = useState<string>(first ?? "look");
  const p = useApp((s) => s.prefs);
  const boot = useApp((s) => s.boot);
  const [langs, setLangs] = useState<string[]>([]);
  const [out, setOut] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    if (tab === "typing" && !langs.length) void attempt(ipc.spellLanguages()).then((l) => l && setLangs(l));
  }, [tab, langs.length]);
  const known = langs.includes(p.lang) || !langs.length ? langs : [p.lang, ...langs];
  return (
    <Dialog tall title="Settings" width={720} onClose={() => openDialog(null)}>
      <div className="flex h-full gap-6 pb-3">
        <div role="tablist" aria-label="Settings" aria-orientation="vertical" className="flex w-36 shrink-0 flex-col gap-0.5">
          {TABS.map(([t, l], i) => (
            <button
              key={t}
              type="button"
              role="tab"
              aria-selected={t === tab}
              tabIndex={t === tab ? 0 : -1}
              data-first={t === tab || undefined}
              onClick={() => setTab(t)}
              onKeyDown={(e) => {
                const d = e.key === "ArrowDown" ? 1 : e.key === "ArrowUp" ? -1 : 0;
                if (!d) return;
                e.preventDefault();
                const j = (i + d + TABS.length) % TABS.length;
                setTab(TABS[j]![0]);
                (e.currentTarget.parentElement?.children[j] as HTMLElement | undefined)?.focus();
              }}
              className={clsx(
                "h-[30px] rounded px-2.5 text-left",
                t === tab ? "bg-moss-soft font-medium" : "text-ink-2 hover:bg-hover hover:text-ink",
              )}
            >
              {l}
            </button>
          ))}
        </div>
        <div role="tabpanel" className="min-w-0 flex-1 overflow-y-auto pr-1">
          {tab === "look" && (
            <Rows>
              <div className="flex flex-col gap-1">
                <span className="text-sm text-ink-2">Light in the room</span>
                <Segments
                  label="Light in the room"
                  value={p.theme}
                  options={[
                    ["system", `As ${systemName}`],
                    ["light", "Late afternoon"],
                    ["dark", "After sunset"],
                  ]}
                  onValue={(v) => setPref("theme", v)}
                />
              </div>
              <Toggle
                label="Dim the tools while I write"
                hint="They come back when you move the mouse."
                value={p.dim}
                onValue={(v) => setPref("dim", v)}
              />
              <Toggle
                label="Keep the line I write on at one height"
                hint="Typewriter scrolling."
                value={p.typewriter}
                onValue={(v) => setPref("typewriter", v)}
              />
              <Toggle label="Light only the current paragraph" value={p.focusPara} onValue={(v) => setPref("focusPara", v)} />
            </Rows>
          )}
          {tab === "page" && (
            <Rows>
              <p className="text-ink-2">Only how the text looks while you write. The finished book has its own design in Make the book.</p>
              <Choice label="Font" value={p.font} options={FONT_NAMES.map((f) => [f, f])} onValue={(v) => setPref("font", v)} />
              <Range label="Size" value={p.size} min={14} max={32} step={1} show={`${p.size} px`} onValue={(v) => setPref("size", v)} />
              <Range
                label="Line height"
                value={p.lead}
                min={1.2}
                max={2.2}
                step={0.05}
                show={p.lead.toFixed(2)}
                onValue={(v) => setPref("lead", v)}
              />
              <Range
                label="Line length"
                value={p.measure}
                min={45}
                max={100}
                step={1}
                show={`about ${p.measure} characters`}
                onValue={(v) => setPref("measure", v)}
              />
              <Segments
                label="Paragraphs"
                value={p.indent ? "indent" : "space"}
                options={[
                  ["indent", "Indented, as in a book"],
                  ["space", "Space between"],
                ]}
                onValue={(v) => setPref("indent", v === "indent")}
              />
              <p
                className="border border-line bg-page px-6 py-4"
                style={{ fontFamily: p.font === "Alegreya" ? '"Alegreya Variable"' : `"${p.font}"`, fontSize: p.size, lineHeight: p.lead }}
              >
                She put her hands under the leaves and began to pull and push some of them aside.
              </p>
            </Rows>
          )}
          {tab === "typing" && (
            <Rows>
              <Toggle
                label="Smart punctuation"
                hint="Curly quotes, a dash for two hyphens, an ellipsis for three dots. Backspace straight after undoes it."
                value={p.smart}
                onValue={(v) => setPref("smart", v)}
              />
              <Choice
                label="Quotation marks"
                value={p.quotes}
                options={[
                  ["english", "“English”"],
                  ["french", "« French »"],
                  ["german", "„German“"],
                ]}
                onValue={(v) => setPref("quotes", v)}
              />
              {hasSpelling && (
                <>
                  <Toggle label="Check spelling as I write" value={p.spell} onValue={(v) => setPref("spell", v)} />
                  <Choice
                    label="Spelling language"
                    value={p.lang}
                    options={known.map((l): [string, string] => [l, langName(l)]).sort((a, b) => a[1].localeCompare(b[1]))}
                    onValue={(v) => setPref("lang", v)}
                  />
                  <p className="text-sm text-ink-2">
                    These are the languages Windows has a dictionary for. Add more in Windows Settings, Time &amp; language.
                  </p>
                </>
              )}
              {!hasSpelling && (
                <p className="text-ink-2">
                  Quillstead has no spell checker on {systemName} yet{hasVoice ? "" : ", and cannot read aloud there"}. Both work on
                  Windows.
                </p>
              )}
              <Toggle label="Mark names of characters and places" value={p.mentions} onValue={(v) => setPref("mentions", v)} />
            </Rows>
          )}
          {tab === "backups" && (
            <Rows>
              <p className="text-ink-2">
                Every change is saved into the book within a second. On top of that Quillstead keeps whole copies: when a book is opened or
                closed, and while you write.
              </p>
              <Choice
                label="While I write"
                value={String(p.backupMinutes)}
                options={[
                  ["10", "Every 10 minutes"],
                  ["20", "Every 20 minutes"],
                  ["60", "Every hour"],
                  ["0", "Only when opening and closing"],
                ]}
                onValue={(v) => setPref("backupMinutes", Number(v))}
              />
              <div>
                <span className="text-sm text-ink-2">Second copy, on another drive or in a synced folder</span>
                <div className="flex items-center gap-2">
                  <p className="min-w-0 flex-1 [overflow-wrap:anywhere]">{p.backupFolder || "None"}</p>
                  {p.backupFolder && (
                    <Button tone="quiet" onClick={() => setPref("backupFolder", "")}>
                      Stop
                    </Button>
                  )}
                  <Button
                    onClick={() => void pickFolder("Choose a folder for the second copy").then((f) => f && setPref("backupFolder", f))}
                  >
                    Choose
                  </Button>
                </div>
              </div>
            </Rows>
          )}
          {tab === "data" && (
            <Rows>
              <div>
                <span className="text-sm text-ink-2">New books go to</span>
                <p className="[overflow-wrap:anywhere]">{boot?.booksDir}</p>
              </div>
              <div>
                <span className="text-sm text-ink-2">Backups and settings are in</span>
                <p className="[overflow-wrap:anywhere]">{boot?.dataDir}</p>
              </div>
              <p className="text-ink-2">Quillstead never goes online. A book is one file: copy it anywhere, and it is all there.</p>
              <div>
                <Button
                  busy={busy}
                  onClick={async () => {
                    const f = await pickFolder("Where should the export go?");
                    if (!f) return;
                    setBusy(true);
                    await saveAll();
                    const r = await attempt(ipc.exportData(f));
                    setBusy(false);
                    if (r) setOut(r);
                  }}
                >
                  Export everything
                </Button>
                <p className="mt-1.5 text-sm text-ink-2">
                  Every book on the shelf as a book file, as Markdown, and with its notes and cast as JSON, together with your settings.
                </p>
                {out && (
                  <p className="mt-2 border-l-[3px] border-moss pl-3 [overflow-wrap:anywhere]">
                    Done: {out}{" "}
                    <button
                      type="button"
                      className="text-moss underline underline-offset-2"
                      onClick={() => void attempt(ipc.showInFolder(out))}
                    >
                      Show
                    </button>
                  </p>
                )}
              </div>
            </Rows>
          )}
          {tab === "about" && (
            <Rows>
              <div className="flex items-center gap-4">
                <Mark size={56} />
                <div>
                  <h3 className="font-serif text-xl font-medium">Quillstead</h3>
                  <p className="num text-ink-2">Version {boot?.version}</p>
                </div>
              </div>
              <p>
                Write a novel, keep it safe, make the book. There is no AI in here, no account, and nothing you write leaves this computer.
              </p>
              <p>
                Free and open source under the GNU Affero General Public License, version 3. It comes without any warranty. Copyright © 2026
                Waseem Anjum.
              </p>
              <div className="flex flex-wrap gap-2">
                <Button onClick={() => void attempt(ipc.openLink("source"))}>Source code</Button>
                <Button onClick={() => void attempt(ipc.openLink("licence"))}>Licence</Button>
                <Button onClick={() => void attempt(ipc.openLink("notices"))}>Third-party notices</Button>
              </div>
              <p className="text-ink-2">
                Set in Alegreya by Juan Pablo del Peral. Pages are laid out by Typst. Quillstead does not look for updates by itself; new
                versions are published with the source code.
              </p>
              <p className="text-ink-2">
                Made by Waseem Anjum.{" "}
                <button
                  type="button"
                  className="underline underline-offset-2 hover:text-ink"
                  onClick={() => void attempt(ipc.openLink("maker"))}
                >
                  fabwaseem.com
                </button>
              </p>
            </Rows>
          )}
        </div>
      </div>
    </Dialog>
  );
}
