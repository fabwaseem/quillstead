// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
/** What differs between Windows, macOS and Linux. Nothing else in the interface asks which one it runs on. */
const agent = typeof navigator === "undefined" ? "" : navigator.userAgent;
export const system: "windows" | "macos" | "linux" = /Windows/.test(agent) ? "windows" : /Mac OS X/.test(agent) ? "macos" : "linux";
export const isMac = system === "macos";
export const systemName = { windows: "Windows", macos: "macOS", linux: "Linux" }[system];

/** Spelling and reading aloud use parts of Windows and have no counterpart on the other systems yet. */
export const hasSpelling = system === "windows";
export const hasVoice = system === "windows";

/** The key that starts shortcuts: Ctrl, or Command on a Mac. */
export const mod = (e: { ctrlKey: boolean; metaKey: boolean }) => (isMac ? e.metaKey : e.ctrlKey);

/** A shortcut the way this system writes it: Ctrl+Shift+K, or ⇧⌘K on a Mac. */
export function keyText(keys: string, mac = isMac): string {
  if (!mac) return keys;
  const parts = keys.split("+");
  const last = parts.pop() ?? "";
  const sign = (name: string, s: string) => (parts.includes(name) ? s : "");
  const names: Record<string, string> = { Enter: "↩", PageDown: "⇟", PageUp: "⇞" };
  return `${sign("Alt", "⌥")}${sign("Shift", "⇧")}${sign("Ctrl", "⌘")}${names[last] ?? last}`;
}
