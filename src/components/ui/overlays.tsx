// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { ContextMenu } from "@base-ui/react/context-menu";
import { Dialog as D } from "@base-ui/react/dialog";
import { Menu as M } from "@base-ui/react/menu";
import { Check, X } from "@phosphor-icons/react";
import clsx from "clsx";
import { type ReactElement, type ReactNode, useRef } from "react";

export function Dialog({
  title,
  text,
  width = 460,
  onClose,
  children,
  footer,
  bare,
  tall,
  scrolls,
}: {
  title: string;
  text?: ReactNode;
  width?: number;
  onClose: () => void;
  children?: ReactNode;
  footer?: ReactNode;
  bare?: boolean;
  tall?: boolean;
  /** Nothing inside takes the focus, so the text itself has to, for the arrow keys. */
  scrolls?: boolean;
}) {
  const popup = useRef<HTMLDivElement>(null);
  return (
    <D.Root open onOpenChange={(o) => !o && onClose()}>
      <D.Portal>
        <D.Backdrop className="fixed inset-0 z-40 bg-[rgb(28_24_12/0.42)] transition-opacity duration-150 data-ending-style:opacity-0 data-starting-style:opacity-0" />
        <D.Popup
          ref={popup}
          initialFocus={() => {
            const el = popup.current;
            if (el?.contains(document.activeElement)) return false;
            return (
              el?.querySelector<HTMLElement>("[data-first]") ??
              el?.querySelector<HTMLElement>("input.field:not(:disabled), .field input:not(:disabled)") ??
              el?.querySelector<HTMLElement>("[data-main]:not(:disabled)") ??
              el ??
              true
            );
          }}
          style={{ width, height: tall ? "min(720px, calc(100vh - 56px))" : undefined }}
          className={clsx(
            "fixed left-1/2 z-40 flex max-h-[calc(100vh-56px)] max-w-[calc(100vw-32px)] -translate-x-1/2 flex-col rounded-lg border border-line bg-raised shadow-float transition-opacity duration-150 outline-none data-ending-style:opacity-0 data-starting-style:opacity-0",
            bare ? "top-20" : "top-1/2 -translate-y-1/2",
          )}
        >
          {bare ? (
            <D.Title className="sr-only">{title}</D.Title>
          ) : (
            <header className="flex items-start gap-4 px-5 pt-4 pb-2">
              <div className="min-w-0 flex-1">
                <D.Title className="font-serif text-xl leading-7">{title}</D.Title>
                {text && <D.Description className="mt-1 break-words text-ink-2">{text}</D.Description>}
              </div>
              <D.Close
                aria-label="Close"
                className="-mt-0.5 -mr-2 grid size-[30px] shrink-0 place-items-center rounded text-ink-2 hover:bg-hover active:bg-press"
              >
                <X size={16} />
              </D.Close>
            </header>
          )}
          {children && (
            <div tabIndex={scrolls ? 0 : undefined} className={clsx("min-h-0 flex-1 overflow-auto", !bare && "px-5 py-2")}>
              {children}
            </div>
          )}
          {footer && <footer className="flex items-center justify-end gap-2 px-5 pt-3 pb-4">{footer}</footer>}
        </D.Popup>
      </D.Portal>
    </D.Root>
  );
}

export type Entry =
  { label: string; keys?: string; run: () => void; off?: boolean; danger?: boolean; on?: boolean } | "-" | { head: string };
const list =
  "pop z-50 min-w-56 max-h-[calc(100vh-24px)] overflow-auto rounded-lg border border-line bg-raised p-1 shadow-float outline-none";
const row =
  "flex h-7 items-center gap-2 rounded pr-2.5 pl-2 outline-none data-highlighted:bg-moss data-highlighted:text-on-moss data-disabled:opacity-40";

function entries(items: Entry[]) {
  const ticks = items.some((e) => typeof e === "object" && "on" in e);
  const tidy = items.filter((e, i) => e !== "-" || (i > 0 && items[i - 1] !== "-" && i < items.length - 1));
  return tidy.map((e, i) =>
    e === "-" ? (
      <M.Separator key={i} className="mx-1 my-1 h-px bg-line" />
    ) : "head" in e ? (
      <div key={i} className="px-2 pt-1.5 pb-0.5 text-sm text-ink-2">
        {e.head}
      </div>
    ) : (
      <M.Item key={`${i} ${e.label}`} disabled={e.off} onClick={e.run} className={clsx(row, e.danger && "text-russet")}>
        {ticks && <span className="w-4 shrink-0">{e.on && <Check size={14} />}</span>}
        <span className="max-w-96 flex-1 truncate">{e.label}</span>
        {e.keys && <span className="num pl-6 text-sm opacity-70">{e.keys}</span>}
      </M.Item>
    ),
  );
}

export function Menu({
  items,
  children,
  align = "start",
  side = "bottom",
}: {
  items: () => Entry[];
  children: ReactElement;
  align?: "start" | "end";
  side?: "top" | "bottom";
}) {
  return (
    <M.Root>
      <M.Trigger render={children as ReactElement<Record<string, unknown>>} />
      <M.Portal>
        <M.Positioner sideOffset={4} align={align} side={side} className="z-50 outline-none">
          <Now items={items} />
        </M.Positioner>
      </M.Portal>
    </M.Root>
  );
}
const Now = ({ items }: { items: () => Entry[] }) => <M.Popup className={list}>{entries(items())}</M.Popup>;

export function Context({ items, children, render }: { items: () => Entry[]; children?: ReactNode; render?: ReactElement }) {
  return (
    <ContextMenu.Root>
      <ContextMenu.Trigger render={render as ReactElement<Record<string, unknown>> | undefined}>{children}</ContextMenu.Trigger>
      <ContextMenu.Portal>
        <ContextMenu.Positioner className="z-50 outline-none">
          <Lazy items={items} />
        </ContextMenu.Positioner>
      </ContextMenu.Portal>
    </ContextMenu.Root>
  );
}
// Built only when the menu opens, so entries reflect what was clicked.
const Lazy = ({ items }: { items: () => Entry[] }) => <ContextMenu.Popup className={list}>{entries(items())}</ContextMenu.Popup>;
