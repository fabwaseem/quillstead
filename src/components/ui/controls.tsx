// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { Select as S } from "@base-ui/react/select";
import { Switch as Sw } from "@base-ui/react/switch";
import { Tooltip } from "@base-ui/react/tooltip";
import { CaretDown, Check, CircleNotch, type Icon } from "@phosphor-icons/react";
import clsx from "clsx";
import { type ComponentProps, type ReactElement, type ReactNode, useEffect, useId, useRef, useState } from "react";

type Side = "top" | "bottom" | "left" | "right";

export function Tip({ label, keys, side = "bottom", children }: { label: string; keys?: string; side?: Side; children: ReactElement }) {
  return (
    <Tooltip.Root>
      <Tooltip.Trigger render={children as ReactElement<Record<string, unknown>>} />
      <Tooltip.Portal>
        <Tooltip.Positioner side={side} sideOffset={6} className="z-50">
          <Tooltip.Popup className="pop flex max-w-72 items-center gap-2.5 rounded bg-ink px-2 py-1 text-sm text-wall shadow-float">
            {label}
            {keys && <span className="num opacity-70">{keys}</span>}
          </Tooltip.Popup>
        </Tooltip.Positioner>
      </Tooltip.Portal>
    </Tooltip.Root>
  );
}

type Tone = "plain" | "main" | "quiet" | "danger";
const tones: Record<Tone, string> = {
  plain: "border-line-strong/60 bg-raised hover:bg-hover active:bg-press",
  main: "border-transparent bg-moss text-on-moss hover:bg-moss-hover active:brightness-90",
  quiet: "border-transparent hover:bg-hover active:bg-press",
  danger: "border-transparent bg-russet text-on-moss hover:brightness-95 active:brightness-90",
};

export function Button({
  tone = "plain",
  busy,
  icon: I,
  className,
  children,
  ...p
}: ComponentProps<"button"> & { tone?: Tone; busy?: boolean; icon?: Icon }) {
  return (
    <button
      type="button"
      {...p}
      data-main={tone === "main" || undefined}
      aria-busy={busy || undefined}
      disabled={p.disabled || busy}
      className={clsx(
        "inline-flex h-[30px] shrink-0 items-center justify-center gap-1.5 rounded border px-3 font-medium whitespace-nowrap transition-colors duration-100 disabled:opacity-45",
        tones[tone],
        className,
      )}
    >
      {busy ? <CircleNotch size={15} className="animate-spin" /> : I && <I size={16} />}
      {children}
    </button>
  );
}

export function IconButton({
  icon: I,
  label,
  keys,
  on,
  side,
  size = 30,
  flip,
  className,
  ...p
}: Omit<ComponentProps<"button">, "children"> & {
  icon: Icon;
  label: string;
  keys?: string;
  on?: boolean;
  side?: Side;
  size?: number;
  flip?: boolean;
}) {
  return (
    <Tip label={label} keys={keys} side={side}>
      <button
        type="button"
        aria-label={label}
        aria-pressed={on}
        {...p}
        style={{ width: size, height: size, ...p.style }}
        className={clsx(
          "grid shrink-0 place-items-center rounded transition-colors duration-100 disabled:opacity-35",
          on ? "bg-moss-soft text-ink hover:brightness-95" : "text-ink-2 hover:bg-hover hover:text-ink active:bg-press",
          className,
        )}
      >
        <I size={17} weight={on ? "fill" : "regular"} mirrored={flip} />
      </button>
    </Tip>
  );
}

export function Labeled({
  label,
  hint,
  error,
  children,
}: {
  label: string;
  hint?: ReactNode;
  error?: string;
  children: (id: string) => ReactNode;
}) {
  const id = useId();
  return (
    <div className="flex min-w-0 flex-col gap-1">
      <label htmlFor={id} className="text-sm text-ink-2">
        {label}
      </label>
      {children(id)}
      {error ? <p className="text-sm text-russet">{error}</p> : hint && <p className="text-sm text-ink-2">{hint}</p>}
    </div>
  );
}

/** Holds what is typed and hands it over when the field is left, or after a pause. */
export function useDraft(value: string, save: (v: string) => void, wait = 900) {
  const [draft, setDraft] = useState<string | null>(null);
  const latest = useRef({ draft, save, value });
  latest.current = { draft, save, value };
  const timer = useRef(0);
  const commit = () => {
    clearTimeout(timer.current);
    const { draft, save, value } = latest.current;
    if (draft !== null && draft !== value) save(draft);
    setDraft(null);
  };
  const flush = useRef(commit);
  flush.current = commit;
  useEffect(
    () => () => {
      const { draft, save, value } = latest.current;
      clearTimeout(timer.current);
      if (draft !== null && draft !== value) save(draft);
    },
    [],
  );
  return {
    value: draft ?? value,
    onChange: (e: { target: { value: string } }) => {
      setDraft(e.target.value);
      clearTimeout(timer.current);
      const v = e.target.value;
      timer.current = window.setTimeout(() => {
        const { save, value } = latest.current;
        if (v !== value) save(v);
      }, wait);
    },
    onBlur: () => flush.current(),
  };
}

export function TextField({
  label,
  hint,
  error,
  value,
  onValue,
  className,
  ...p
}: Omit<ComponentProps<"input">, "value"> & {
  label: string;
  hint?: ReactNode;
  error?: string;
  value: string;
  onValue: (v: string) => void;
}) {
  return (
    <Labeled label={label} hint={hint} error={error}>
      {(id) => (
        <input
          id={id}
          spellCheck={false}
          autoComplete="off"
          aria-invalid={!!error}
          {...p}
          value={value}
          onChange={(e) => onValue(e.target.value)}
          className={clsx("field", className)}
        />
      )}
    </Labeled>
  );
}

export function DraftField({
  label,
  hint,
  value,
  onSave,
  ...p
}: { label: string; hint?: ReactNode; value: string; onSave: (v: string) => void } & Omit<ComponentProps<"input">, "value">) {
  const d = useDraft(value, onSave);
  return (
    <Labeled label={label} hint={hint}>
      {(id) => <input id={id} spellCheck={false} autoComplete="off" {...p} {...d} className="field" />}
    </Labeled>
  );
}
export function DraftArea({
  label,
  hint,
  value,
  onSave,
  rows = 3,
  ...p
}: { label: string; hint?: ReactNode; value: string; onSave: (v: string) => void } & Omit<ComponentProps<"textarea">, "value">) {
  const d = useDraft(value, onSave);
  return (
    <Labeled label={label} hint={hint}>
      {(id) => <textarea id={id} rows={rows} spellCheck={false} {...p} {...d} className="field" />}
    </Labeled>
  );
}

/** A number that can be left empty when `empty` names what that means. */
export function NumberField({
  label,
  value,
  onValue,
  min,
  max,
  step = 1,
  unit,
  empty,
  hint,
}: {
  label: string;
  value: number | null;
  onValue: (n: number | null) => void;
  min: number;
  max: number;
  step?: number;
  unit?: string;
  empty?: string;
  hint?: ReactNode;
}) {
  const [text, setText] = useState<string | null>(null);
  const shown = text ?? (value === null ? "" : String(value));
  const commit = () => {
    if (text === null) return;
    const n = Number(text.replace(",", "."));
    if (text.trim() === "") onValue(empty !== undefined ? null : min);
    else if (Number.isFinite(n)) onValue(Math.max(min, Math.min(max, n)));
    setText(null);
  };
  const nudge = (d: number) => {
    const n = Math.round(((value ?? Number(empty) ?? min) + d * step) * 1000) / 1000;
    setText(null);
    if (Number.isFinite(n)) onValue(Math.max(min, Math.min(max, n)));
  };
  return (
    <Labeled label={label} hint={hint}>
      {(id) => (
        <div className="relative">
          <input
            id={id}
            inputMode="decimal"
            autoComplete="off"
            value={shown}
            placeholder={empty}
            onChange={(e) => setText(e.target.value)}
            onBlur={commit}
            onKeyDown={(e) => {
              if (e.key === "Enter") commit();
              else if (e.key === "ArrowUp" || e.key === "ArrowDown") {
                e.preventDefault();
                nudge(e.key === "ArrowUp" ? 1 : -1);
              }
            }}
            className={clsx("field num", unit && "pr-12")}
          />
          {unit && <span className="pointer-events-none absolute top-[5px] right-2.5 text-sm text-ink-2">{unit}</span>}
        </div>
      )}
    </Labeled>
  );
}

export function Choice<T extends string>({
  label,
  value,
  options,
  onValue,
  bare,
}: {
  label: string;
  value: T;
  options: [T, string][];
  onValue: (v: T) => void;
  bare?: boolean;
}) {
  return (
    <S.Root items={options.map(([value, label]) => ({ value, label }))} value={value} onValueChange={(v) => v !== null && onValue(v as T)}>
      <div className="flex min-w-0 flex-col gap-1">
        {!bare && <S.Label className="text-sm text-ink-2">{label}</S.Label>}
        <S.Trigger aria-label={bare ? label : undefined} className="field flex items-center justify-between gap-2 text-left">
          <S.Value className="truncate" />
          <S.Icon className="shrink-0">
            <CaretDown size={13} />
          </S.Icon>
        </S.Trigger>
      </div>
      <S.Portal>
        <S.Positioner sideOffset={4} className="z-50" alignItemWithTrigger={false}>
          <S.Popup className="pop max-h-80 min-w-[var(--anchor-width)] overflow-auto rounded-lg border border-line bg-raised p-1 shadow-float outline-none">
            {options.map(([v, l]) => (
              <S.Item
                key={v}
                value={v}
                className="flex h-7 items-center gap-2 rounded pr-4 pl-2 outline-none data-highlighted:bg-moss data-highlighted:text-on-moss"
              >
                <span className="w-4">
                  <S.ItemIndicator>
                    <Check size={14} />
                  </S.ItemIndicator>
                </span>
                <S.ItemText>{l}</S.ItemText>
              </S.Item>
            ))}
          </S.Popup>
        </S.Positioner>
      </S.Portal>
    </S.Root>
  );
}

export function Toggle({ label, hint, value, onValue }: { label: string; hint?: string; value: boolean; onValue: (v: boolean) => void }) {
  const id = useId();
  return (
    <div className="flex items-start gap-3">
      <Sw.Root
        id={id}
        checked={value}
        onCheckedChange={onValue}
        className="mt-0.5 flex h-[18px] w-8 shrink-0 items-center rounded-full border border-line-strong bg-page px-0.5 transition-colors data-checked:border-moss data-checked:bg-moss"
      >
        <Sw.Thumb className="size-3 rounded-full bg-line-strong transition-transform duration-150 data-checked:translate-x-3.5 data-checked:bg-on-moss" />
      </Sw.Root>
      <label htmlFor={id} className="min-w-0">
        {label}
        {hint && <span className="block text-sm text-ink-2">{hint}</span>}
      </label>
    </div>
  );
}

export function Segments<T extends string>({
  label,
  value,
  options,
  onValue,
  className,
}: {
  label: string;
  value: T;
  options: [T, string][];
  onValue: (v: T) => void;
  className?: string;
}) {
  return (
    <div role="radiogroup" aria-label={label} className={clsx("inline-flex h-[30px] rounded border border-line bg-shelf p-0.5", className)}>
      {options.map(([v, l], i) => (
        <button
          key={v}
          type="button"
          role="radio"
          aria-checked={v === value}
          tabIndex={v === value ? 0 : -1}
          onClick={() => onValue(v)}
          onKeyDown={(e) => {
            const d = e.key === "ArrowRight" ? 1 : e.key === "ArrowLeft" ? -1 : 0;
            const next = d && options[(i + d + options.length) % options.length];
            if (next) {
              onValue(next[0]);
              (e.currentTarget.parentElement?.children[(i + d + options.length) % options.length] as HTMLElement | undefined)?.focus();
            }
          }}
          className={clsx(
            "flex-1 rounded-sm px-2.5 whitespace-nowrap transition-colors",
            v === value ? "bg-page font-medium shadow-[0_1px_2px_rgb(50_40_16/0.18)]" : "text-ink-2 hover:text-ink",
          )}
        >
          {l}
        </button>
      ))}
    </div>
  );
}

export const COLORS = ["moss", "fern", "gold", "candle", "russet", "rose", "plum", "slate", "bark"] as const;
export const colorVar = (c: string) => `var(--c-${(COLORS as readonly string[]).includes(c) ? c : "slate"})`;
export function Swatches({ value, onValue }: { value: string; onValue: (c: string) => void }) {
  return (
    <div role="radiogroup" aria-label="Colour" className="flex gap-1.5">
      {COLORS.map((c) => (
        <button
          key={c}
          type="button"
          role="radio"
          aria-checked={c === value}
          aria-label={c}
          onClick={() => onValue(c)}
          className={clsx("size-5 rounded-full border-2", c === value ? "border-ink" : "border-transparent hover:border-line-strong")}
          style={{ background: colorVar(c) }}
        />
      ))}
    </div>
  );
}

export function Empty({ title, children, action }: { title: string; children?: ReactNode; action?: ReactNode }) {
  return (
    <div className="mx-auto flex max-w-sm flex-col items-center gap-2 px-6 py-10 text-center">
      <h3 className="font-serif text-lg">{title}</h3>
      {children && <p className="text-ink-2">{children}</p>}
      {action && <div className="mt-2 flex gap-2">{action}</div>}
    </div>
  );
}
