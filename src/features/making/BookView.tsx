// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import {
  BookOpenText,
  CaretLeft,
  CaretRight,
  CircleNotch,
  DeviceTablet,
  FileDoc,
  FileText,
  Image as ImageIcon,
  MarkdownLogo,
  Printer,
  X,
} from "@phosphor-icons/react";
import clsx from "clsx";
import { type ReactNode, useEffect, useRef, useState } from "react";
import { pickFile, pickTarget, saveAll } from "@/app/actions";
import { attempt, fail, get, openDialog, set, useApp } from "@/app/store";
import { Button, Choice, Empty, IconButton, NumberField, Segments, Toggle } from "@/components/ui/controls";
import {
  type AppError,
  coverUrl,
  type Design,
  type Exported,
  ipc,
  isError,
  type Job,
  type Laid,
  pageUrl,
  type Shelf,
  type Theme,
} from "@/lib/ipc";
import { nameOf, treeOf } from "@/lib/tree";
import { num, plural } from "@/lib/words";

const NUMERAL = { none: "", digit: "7", word: "Seven", roman: "VII" } as const;
const face = (f: string) => (f === "Alegreya" ? '"Alegreya Variable", serif' : `"${f}", serif`);

let shelfCache: Shelf | null = null;

function setDesign(c: Partial<Design>) {
  const design = { ...get().design, ...c };
  set({ design });
  void attempt(ipc.metaSet("design", design));
}

/** The head of a chapter as this theme sets it, small enough to compare. */
function Specimen({ t, on, onPick }: { t: Theme; on: boolean; onPick: () => void }) {
  return (
    <button
      type="button"
      role="radio"
      aria-checked={on}
      onClick={onPick}
      title={t.note}
      className={clsx(
        "flex h-[92px] flex-col items-center justify-start overflow-hidden border bg-page px-2 pt-2 text-center transition-colors",
        on ? "border-moss outline-2 outline-moss" : "border-line hover:border-line-strong",
      )}
    >
      <span className="text-[12px] leading-4 text-ink-2" style={{ fontFamily: face(t.display) }}>
        {NUMERAL[t.number] || "\u00a0"}
      </span>
      <span className="w-full truncate text-[18px] leading-6" style={{ fontFamily: face(t.display) }}>
        {t.name}
      </span>
      <span className="mt-1 line-clamp-2 text-left text-[9px] leading-[12px] text-ink-2" style={{ fontFamily: face(t.body) }}>
        One of the strange things about living in the world is that it is only now and then one is quite sure.
      </span>
    </button>
  );
}

const Group = ({ title, children }: { title: string; children: ReactNode }) => (
  <section className="flex flex-col gap-2.5">
    <h2 className="font-serif text-lg font-medium">{title}</h2>
    {children}
  </section>
);

function Settings({ shelf, d }: { shelf: Shelf; d: Design }) {
  const t = shelf.themes.find((x) => x.id === d.theme) ?? shelf.themes[0]!;
  return (
    <div className="flex w-[318px] shrink-0 flex-col gap-6 overflow-y-auto border-r border-line px-4 py-4">
      <Group title="Interior">
        <div role="radiogroup" aria-label="Theme" className="grid grid-cols-2 gap-2">
          {shelf.themes.map((x) => (
            <Specimen
              key={x.id}
              t={x}
              on={x.id === t.id}
              onPick={() =>
                setDesign({ theme: x.id, size: null, leading: null, opening: null, ornament: null, number: null, justify: null })
              }
            />
          ))}
        </div>
        <p className="text-ink-2">{t.note}</p>
      </Group>
      <Group title="Chapters">
        <div className="grid grid-cols-2 gap-3">
          <Choice
            label="Number"
            value={d.number ?? t.number}
            options={[
              ["none", "None"],
              ["digit", "7"],
              ["word", "Seven"],
              ["roman", "VII"],
            ]}
            onValue={(v) => setDesign({ number: v === t.number ? null : v })}
          />
          <Choice
            label="First line"
            value={d.opening ?? t.opening}
            options={[
              ["plain", "Plain"],
              ["caps", "Small capitals"],
              ["drop", "Drop capital"],
            ]}
            onValue={(v) => setDesign({ opening: v === t.opening ? null : v })}
          />
        </div>
        <span className="text-sm text-ink-2">Between scenes</span>
        <div role="radiogroup" aria-label="Between scenes" className="-mt-1.5 grid grid-cols-3 gap-1.5">
          {shelf.ornaments.map(([id, w, h, svg]) => {
            const on = (d.ornament ?? t.ornament) === id;
            return (
              <button
                key={id}
                type="button"
                role="radio"
                aria-checked={on}
                aria-label={id}
                onClick={() => setDesign({ ornament: id === t.ornament ? null : id })}
                className={clsx(
                  "grid h-9 place-items-center border bg-page",
                  on ? "border-moss outline-1 outline-moss" : "border-line hover:border-line-strong",
                )}
              >
                {id === "asterisks" ? (
                  <span className="font-serif tracking-[0.3em]">***</span>
                ) : id === "space" ? (
                  <span className="text-sm text-ink-2">space</span>
                ) : (
                  // biome-ignore lint/security/noDangerouslySetInnerHtml: shapes compiled into the program
                  <svg width={w} height={h} viewBox={`0 0 ${w} ${h}`} aria-hidden="true" dangerouslySetInnerHTML={{ __html: svg }} />
                )}
              </button>
            );
          })}
        </div>
        <Toggle label="Start chapters on a right-hand page" value={d.rightPage ?? false} onValue={(v) => setDesign({ rightPage: v })} />
      </Group>
      <Group title="Printed page">
        <Choice
          label="Trim size"
          value={d.trim}
          options={shelf.trims.map((x) => [x[0], x[3]])}
          onValue={(trim) => setDesign({ trim, inside: null, outside: null, top: null, bottom: null })}
        />
        <div className="grid grid-cols-2 gap-3">
          <NumberField
            label="Type size"
            unit="pt"
            step={0.5}
            min={8}
            max={20}
            empty={String(t.size)}
            value={d.size ?? null}
            onValue={(size) => setDesign({ size })}
          />
          <NumberField
            label="Line height"
            unit="×"
            step={0.02}
            min={1.1}
            max={2}
            empty={String(t.leading)}
            value={d.leading ?? null}
            onValue={(leading) => setDesign({ leading })}
          />
          <NumberField
            label="Inside margin"
            unit="in"
            step={0.05}
            min={0.3}
            max={2}
            empty="auto"
            value={d.inside ?? null}
            onValue={(inside) => setDesign({ inside })}
          />
          <NumberField
            label="Outside margin"
            unit="in"
            step={0.05}
            min={0.25}
            max={2}
            empty="auto"
            value={d.outside ?? null}
            onValue={(outside) => setDesign({ outside })}
          />
          <NumberField
            label="Top margin"
            unit="in"
            step={0.05}
            min={0.3}
            max={2}
            empty="auto"
            value={d.top ?? null}
            onValue={(top) => setDesign({ top })}
          />
          <NumberField
            label="Bottom margin"
            unit="in"
            step={0.05}
            min={0.3}
            max={2}
            empty="auto"
            value={d.bottom ?? null}
            onValue={(bottom) => setDesign({ bottom })}
          />
        </div>
        <Toggle
          label="Author and title at the head of the page"
          value={d.runningHeads ?? true}
          onValue={(v) => setDesign({ runningHeads: v })}
        />
        <Toggle label="Straight right edge" value={d.justify ?? !t.ragged} onValue={(v) => setDesign({ justify: v })} />
        <Toggle label="Hyphenate" value={d.hyphenate ?? true} onValue={(v) => setDesign({ hyphenate: v })} />
      </Group>
      <Group title="E-book">
        <Toggle
          label="Leave the book fonts out"
          hint="Smaller file. Readers then use a font of their own."
          value={d.noFonts ?? false}
          onValue={(v) => setDesign({ noFonts: v })}
        />
      </Group>
    </div>
  );
}

function Sheets({ laid, at, setAt }: { laid: Laid; at: number; setAt: (n: number) => void }) {
  const box = useRef<HTMLDivElement>(null);
  const [size, setSize] = useState({ w: 0, h: 0 });
  useEffect(() => {
    const el = box.current;
    if (!el) return;
    const o = new ResizeObserver(() => setSize({ w: el.clientWidth, h: el.clientHeight }));
    o.observe(el);
    return () => o.disconnect();
  }, []);
  // A book opens on a right-hand page: page 1 stands alone, then 2 and 3 face each other.
  const left = at === 0 ? null : at % 2 ? at : at - 1;
  const right = left === null ? 0 : left + 1;
  const h = Math.max(120, Math.min(size.h - 40, ((size.w - 64) / 2) * (laid.height / laid.width)));
  const w = (h * laid.width) / laid.height;
  const px = Math.min(2400, Math.round(w * window.devicePixelRatio));
  const page = (p: number | null, side: "l" | "r") => (
    <div style={{ width: w, height: h }} className={clsx("relative shrink-0", p !== null && p < laid.pages && "bg-[#fdfbf5] shadow-page")}>
      {p !== null && p < laid.pages && size.h > 0 && (
        <img
          key={`${laid.key}/${p}`}
          src={pageUrl(laid.key, p, px)}
          alt={`Page ${p + 1}`}
          width={w}
          height={h}
          draggable={false}
          data-page={p}
          className="block size-full"
        />
      )}
      {p !== null && p < laid.pages && (
        <span
          className={clsx(
            "pointer-events-none absolute inset-y-0 w-8",
            side === "l" ? "right-0 bg-linear-to-l" : "left-0 bg-linear-to-r",
            "from-[rgb(60_48_20/0.13)] to-transparent",
          )}
        />
      )}
    </div>
  );
  return (
    <div
      ref={box}
      // biome-ignore lint/a11y/noNoninteractiveTabindex: arrow keys turn the pages
      tabIndex={0}
      role="group"
      aria-label={`Pages ${left === null ? 1 : left + 1} to ${Math.min(laid.pages, right + 1)}`}
      onKeyDown={(e) => {
        const d = e.key === "ArrowRight" || e.key === "PageDown" ? 2 : e.key === "ArrowLeft" || e.key === "PageUp" ? -2 : 0;
        if (d) setAt(Math.max(0, Math.min(laid.pages - 1, right + d)));
        else if (e.key === "Home") setAt(0);
        else if (e.key === "End") setAt(laid.pages - 1);
        else return;
        e.preventDefault();
      }}
      onWheel={(e) => Math.abs(e.deltaY) > 20 && setAt(Math.max(0, Math.min(laid.pages - 1, right + (e.deltaY > 0 ? 2 : -2))))}
      className="flex min-h-0 flex-1 items-center justify-center overflow-hidden focus-visible:-outline-offset-2"
    >
      {page(left, "l")}
      {page(right, "r")}
    </div>
  );
}

let jobNo = 1;
const safe = (s: string) =>
  s
    .replace(/[\\/:*?"<>|]/g, " ")
    .replace(/\s+/g, " ")
    .trim() || "Book";

function Item({ icon: I, name, text, go, busy }: { icon: typeof Printer; name: string; text: string; go: () => void; busy: boolean }) {
  return (
    <button
      type="button"
      disabled={busy}
      onClick={go}
      className="flex w-full items-start gap-3 border-t border-line px-1 py-2.5 text-left transition-colors hover:bg-raised disabled:opacity-50"
    >
      <I size={20} className="mt-0.5 shrink-0 text-moss" />
      <span className="min-w-0">
        <span className="block font-medium">{name}</span>
        <span className="block text-sm text-ink-2">{text}</span>
      </span>
    </button>
  );
}

function Export() {
  const design = useApp((s) => s.design);
  const book = useApp((s) => s.book);
  const project = useApp((s) => s.project);
  const [busy, setBusy] = useState<{ id: number; what: string } | null>(null);
  const [done, setDone] = useState<Exported | null>(null);
  const [error, setError] = useState<AppError | null>(null);
  const [ms, setMs] = useState({
    courier: false,
    a4: !/^en-(US|CA)$/.test(book?.language ?? ""),
    single: false,
    markup: false,
    titlePage: true,
  });
  const title = safe(book?.title ?? "");
  const make = async (what: string, ext: string, job: Job, suffix = "") => {
    const path = await pickTarget(`Save the ${what}`, `${title}${suffix}.${ext}`, [{ name: what, extensions: [ext] }]);
    if (!path || !(await saveAll())) return;
    const id = jobNo++;
    setBusy({ id, what });
    setDone(null);
    setError(null);
    try {
      setDone(await ipc.export(path, job, id));
    } catch (e) {
      if (isError(e)) {
        if (e.code !== "cancelled") setError(e);
      } else fail(e);
    } finally {
      setBusy(null);
    }
  };
  const cover = async (path: string | null) => {
    const r = await attempt(ipc.coverSet(path).then((x) => ({ x })));
    if (!r) return;
    set((s) => ({ project: s.project && { ...s.project, hasCover: !!r.x, coverStamp: Date.now() } }));
  };
  return (
    <div className="flex w-[290px] shrink-0 flex-col gap-6 overflow-y-auto border-l border-line px-4 py-4">
      <Group title="Cover">
        <div className="flex gap-3">
          <div className="grid h-[120px] w-20 shrink-0 place-items-center overflow-hidden border border-line bg-page text-ink-2">
            {project?.hasCover ? (
              <img src={coverUrl(project.coverStamp)} alt="Cover" className="size-full object-cover" />
            ) : (
              <ImageIcon size={22} />
            )}
          </div>
          <div className="flex min-w-0 flex-col items-start gap-1.5">
            <p className="text-sm text-ink-2">For the e-book. Shops like 1600 × 2560 pixels.</p>
            <Button
              onClick={() =>
                void pickFile("Choose a cover picture", [{ name: "Pictures", extensions: ["jpg", "jpeg", "png", "webp"] }]).then((p) =>
                  p ? cover(p) : undefined,
                )
              }
            >
              {project?.hasCover ? "Change" : "Choose a picture"}
            </Button>
            {project?.hasCover && (
              <Button tone="quiet" onClick={() => void cover(null)}>
                Remove
              </Button>
            )}
          </div>
        </div>
      </Group>
      <Group title="Make">
        <div className="border-b border-line">
          <Item
            busy={!!busy}
            icon={DeviceTablet}
            name="E-book (EPUB 3)"
            text="For Kindle, Kobo, Apple Books and every other shop."
            go={() => void make("e-book", "epub", { kind: "epub", design })}
          />
          <Item
            busy={!!busy}
            icon={Printer}
            name="Print-ready PDF"
            text="The pages shown here, at trim size with fonts inside."
            go={() => void make("print PDF", "pdf", { kind: "pdf", design }, " (print)")}
          />
          <Item
            busy={!!busy}
            icon={MarkdownLogo}
            name="Markdown"
            text="The whole text with chapters, for any other program."
            go={() => void make("Markdown file", "md", { kind: "markdown" })}
          />
          <Item
            busy={!!busy}
            icon={FileText}
            name="Plain text"
            text="Nothing but the words."
            go={() => void make("text file", "txt", { kind: "text" })}
          />
        </div>
      </Group>
      <Group title="Manuscript for agents and editors">
        <p className="-mt-1.5 text-sm text-ink-2">
          Double-spaced, with your name, the title and page numbers at the head, the way agents ask for it.
        </p>
        <Segments
          label="Font"
          value={ms.courier ? "courier" : "times"}
          options={[
            ["times", "Times New Roman"],
            ["courier", "Courier New"],
          ]}
          onValue={(v) => setMs({ ...ms, courier: v === "courier" })}
        />
        <Segments
          label="Paper"
          value={ms.a4 ? "a4" : "letter"}
          options={[
            ["a4", "A4"],
            ["letter", "US Letter"],
          ]}
          onValue={(v) => setMs({ ...ms, a4: v === "a4" })}
        />
        <Toggle label="Title page with contact details" value={ms.titlePage} onValue={(titlePage) => setMs({ ...ms, titlePage })} />
        <Toggle label="Keep comments and revision marks" value={ms.markup} onValue={(markup) => setMs({ ...ms, markup })} />
        <p className="text-sm text-ink-2">
          Sending it to an editor? When it comes back,{" "}
          <button type="button" className="text-moss underline underline-offset-4" onClick={() => openDialog({ type: "returned" })}>
            take in the changes
          </button>{" "}
          scene by scene.
        </p>
        <div className="flex gap-2">
          <Button
            icon={FileDoc}
            disabled={!!busy}
            onClick={() => void make("Word manuscript", "docx", { kind: "docx", options: ms }, " (manuscript)")}
          >
            Word (DOCX)
          </Button>
          <Button disabled={!!busy} onClick={() => void make("manuscript PDF", "pdf", { kind: "submission", a4: ms.a4 }, " (manuscript)")}>
            PDF
          </Button>
        </div>
      </Group>
      <div aria-live="polite" className="sticky bottom-0 -mx-4 mt-auto bg-wall px-4 empty:hidden">
        {busy && (
          <div className="flex items-center gap-2 border-t border-line py-3">
            <CircleNotch size={16} className="animate-spin" />
            <span className="flex-1">Making the {busy.what}</span>
            <Button tone="quiet" onClick={() => void ipc.stopJob(busy.id)}>
              Stop
            </Button>
          </div>
        )}
        {error && (
          <div className="flex gap-2 border-t-2 border-russet py-3">
            <p className="min-w-0 flex-1 [overflow-wrap:anywhere]">
              {error.message} <span className="text-ink-2">{error.hint}</span>
            </p>
            <IconButton icon={X} label="Dismiss" onClick={() => setError(null)} />
          </div>
        )}
        {done && (
          <div className="flex flex-col gap-1.5 border-t-2 border-moss py-3">
            <p className="[overflow-wrap:anywhere]">
              <span className="font-medium">Made. </span>
              {done.path.split(/[\\/]/).at(-1)}
              <span className="num text-ink-2">
                {", "}
                {done.pages ? `${plural(done.pages, "page")}, ` : ""}
                {done.bytes > 1e6 ? `${(done.bytes / 1e6).toFixed(1)} MB` : `${Math.ceil(done.bytes / 1000)} KB`}
              </span>
            </p>
            {done.notes.map((n) => (
              <p key={n} className="text-sm text-ink-2">
                {n}
              </p>
            ))}
            <div className="flex gap-2">
              <Button onClick={() => void attempt(ipc.openMade(done.path))}>Open</Button>
              <Button tone="quiet" onClick={() => void attempt(ipc.showInFolder(done.path))}>
                Show in folder
              </Button>
            </div>
          </div>
        )}
      </div>
    </div>
  );
}

export function BookView() {
  const design = useApp((s) => s.design);
  const nodes = useApp((s) => s.nodes);
  const book = useApp((s) => s.book);
  const [shelf, setShelf] = useState<Shelf | null>(shelfCache);
  const [laid, setLaid] = useState<Laid | null>(null);
  const [error, setError] = useState<AppError | null>(null);
  const [busy, setBusy] = useState(true);
  const [at, setAt] = useState(0);
  const t = treeOf(nodes);
  useEffect(() => {
    if (!shelfCache)
      void attempt(ipc.themes()).then((s) => {
        if (!s) return;
        shelfCache = s;
        setShelf(s);
      });
  }, []);
  // What the pages depend on besides the design.
  const text = [...nodes.values()].reduce(
    (a, n) => a + n.rev * 7 + n.pos + (n.include ? 1 : 0) + (n.numbered ? 2 : 0) + (n.trashed ? 5 : 0) + n.title.length,
    nodes.size,
  );
  // biome-ignore lint/correctness/useExhaustiveDependencies: `text` stands for the nodes
  useEffect(() => {
    let old = false;
    setBusy(true);
    const go = setTimeout(async () => {
      await saveAll();
      try {
        const l = await ipc.bookLay(design);
        if (old) return;
        setLaid((was) => {
          // Stay at the same place in the story when the type changes size.
          if (was && was.pages !== l.pages) setAt((p) => Math.max(0, Math.min(l.pages - 1, Math.round((p / was.pages) * l.pages))));
          return l;
        });
        set({ laid: { key: l.key, pages: l.pages, spine: l.spine } });
        setError(null);
      } catch (e) {
        if (!old && isError(e)) setError(e);
      }
      if (!old) setBusy(false);
    }, 220);
    return () => {
      old = true;
      clearTimeout(go);
    };
  }, [design, text, book]);
  const chapters = laid?.chapters ?? [];
  const cur = [...chapters].reverse().find((c) => c[1] <= at + 1);
  return (
    <div data-making className="flex min-h-0 flex-1">
      {shelf ? <Settings shelf={shelf} d={design} /> : <div className="w-[318px] shrink-0 border-r border-line" />}
      <div className="flex min-w-0 flex-1 flex-col">
        <div className="flex h-11 shrink-0 items-center gap-2 border-b border-line px-3">
          {laid && !error && (
            <>
              <IconButton icon={CaretLeft} label="Pages before" keys="←" disabled={at === 0} onClick={() => setAt(Math.max(0, at - 2))} />
              <IconButton
                icon={CaretRight}
                label="Next pages"
                keys="→"
                disabled={at >= laid.pages - 1}
                onClick={() => setAt(Math.min(laid.pages - 1, at === 0 ? 1 : at + 2))}
              />
              <div className="w-60 min-w-24 shrink">
                <Choice
                  bare
                  label="Go to"
                  value={cur ? String(cur[0]) : "front"}
                  options={[
                    ["front", "Front matter"],
                    ...chapters.map(([id], i): [string, string] => {
                      const n = nodes.get(id);
                      return [String(id), n ? `${t.number(id) && n.title ? `${t.number(id)}. ` : ""}${nameOf(n, t)}` : `Chapter ${i + 1}`];
                    }),
                  ]}
                  onValue={(v) => setAt(v === "front" ? 0 : (chapters.find((c) => String(c[0]) === v)?.[1] ?? 0))}
                />
              </div>
              <span className="num min-w-28 flex-1 text-sm leading-4 text-ink-2">
                {num(at + 1)} of {plural(laid.pages, "page")}, spine {laid.spine} mm on cream paper
              </span>
            </>
          )}
          {busy && <CircleNotch size={16} className="ml-auto animate-spin text-ink-2" aria-label="Setting the pages" />}
        </div>
        {error ? (
          <div className="grid flex-1 place-items-center">
            <Empty title={error.message} action={<Button onClick={() => set({ view: "write" })}>Go to the text</Button>}>
              {error.hint}
            </Empty>
          </div>
        ) : laid ? (
          <Sheets laid={laid} at={at} setAt={setAt} />
        ) : (
          <div className="grid flex-1 place-items-center text-ink-2">
            <span className="flex items-center gap-2">
              <BookOpenText size={20} />
              Setting the pages
            </span>
          </div>
        )}
      </div>
      <Export />
    </div>
  );
}
