// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { CheckCircle, Info, Warning, X } from "@phosphor-icons/react";
import clsx from "clsx";
import { AnimatePresence, motion } from "motion/react";
import { dismiss, useApp } from "@/app/store";

/** Messages have a strip of their own above the status bar: they cover nothing, and the line being written stays where it is. */
export function Notes() {
  const notes = useApp((s) => s.notes);
  return (
    <div role="status" aria-live="polite" className="shrink-0">
      <AnimatePresence initial={false}>
        {notes.map((n) => {
          const I = n.tone === "bad" ? Warning : n.tone === "good" ? CheckCircle : Info;
          return (
            <motion.div
              key={n.id}
              initial={{ height: 0 }}
              animate={{ height: "auto" }}
              exit={{ height: 0 }}
              transition={{ duration: 0.16 }}
              className="overflow-hidden"
            >
              <div
                className={clsx(
                  "flex items-start gap-2.5 border-t border-line px-4 py-1.5",
                  n.tone === "bad" ? "bg-russet-soft" : "bg-raised",
                )}
              >
                <I
                  size={17}
                  weight="fill"
                  className={clsx("mt-1.5 shrink-0", n.tone === "bad" ? "text-russet" : n.tone === "good" ? "text-moss" : "text-candle")}
                />
                <p className="min-w-0 flex-1 py-1 [overflow-wrap:anywhere]">
                  {n.text}
                  {n.hint && <span className="text-ink-2"> {n.hint}</span>}
                </p>
                {n.action && (
                  <button
                    type="button"
                    className="h-7 shrink-0 rounded px-2 font-medium text-moss underline-offset-4 hover:underline"
                    onClick={() => {
                      dismiss(n.id);
                      n.action?.run();
                    }}
                  >
                    {n.action.label}
                  </button>
                )}
                <button
                  type="button"
                  aria-label="Dismiss"
                  onClick={() => dismiss(n.id)}
                  className="grid size-7 shrink-0 place-items-center rounded text-ink-2 hover:bg-hover"
                >
                  <X size={14} />
                </button>
              </div>
            </motion.div>
          );
        })}
      </AnimatePresence>
    </div>
  );
}
