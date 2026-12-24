// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import * as a from "@/app/actions";
import { get, set } from "@/app/store";
import type { Entry } from "@/components/ui/overlays";
import type { Node } from "@/lib/ipc";
import { keyText } from "@/lib/system";
import { treeOf } from "@/lib/tree";

export const STATUSES: [string, string][] = [
  ["", "No status"],
  ["idea", "Idea"],
  ["draft", "First draft"],
  ["revised", "Revised"],
  ["final", "Final"],
];
export const statusName = (s: string) => STATUSES.find((x) => x[0] === s)?.[1] ?? s;

/** One menu for a scene, chapter or page, wherever it is shown. */
export function sceneMenu(node: Node, extra: { split?: () => void; join?: () => void; rename?: () => void } = {}): Entry[] {
  const s = get();
  const ids = s.sel.includes(node.id) && s.sel.length > 1 ? s.sel : [node.id];
  const many = ids.length > 1;
  const body = node.section === "body";
  const scenes = ids.every((i) => s.nodes.get(i)?.kind === "scene");
  const out: Entry[] = [
    { label: "Open", keys: "Enter", run: () => a.goTo(node.id, "start"), off: many },
    ...(extra.rename ? [{ label: "Rename", keys: "F2", run: extra.rename, off: many }] : []),
    "-",
  ];
  if (body) {
    out.push(
      { label: "New scene after", keys: keyText("Ctrl+Enter"), run: () => void a.addNode("scene", { after: node.id }) },
      { label: "New chapter after", keys: keyText("Ctrl+Shift+Enter"), run: () => void a.addNode("chapter", { after: node.id }) },
      { label: "New part", run: () => void a.addNode("part", { after: node.id }) },
      "-",
    );
    if (extra.split) out.push({ label: "Split at the caret", keys: keyText("Ctrl+Alt+Enter"), run: extra.split });
    if (extra.join) out.push({ label: "Join with the scene before", keys: keyText("Ctrl+Alt+J"), run: extra.join });
    if (scenes && many) out.push({ label: `Join ${ids.length} scenes`, run: () => void a.joinScenes(ids) });
    if (scenes) {
      const t = treeOf(s.nodes);
      const chapters = t.kids(null).flatMap((n) => (n.kind === "part" ? t.kids(n.id) : [n]));
      const i = chapters.findIndex((c) => c.id === node.parent);
      const up = chapters[i - 1];
      const down = chapters[i + 1];
      if (up) out.push({ label: "Move to the chapter before", run: () => void a.moveNodes(ids, up.id, Number.MAX_SAFE_INTEGER) });
      if (down) out.push({ label: "Move to the next chapter", run: () => void a.moveNodes(ids, down.id, 0) });
    }
    out.push(
      "-",
      { head: "Status" },
      ...STATUSES.map(([v, l]) => ({ label: l, on: node.status === v, run: () => void a.changeNode(ids, { status: v }) })),
      "-",
    );
  }
  if (node.kind === "chapter")
    out.push({ label: "Chapter has a number", on: node.numbered, run: () => void a.changeNode(ids, { numbered: !node.numbered }) });
  if (node.section !== "notes")
    out.push({ label: "Include in the finished book", on: node.include, run: () => void a.changeNode(ids, { include: !node.include }) });
  out.push({ label: "Duplicate", run: () => void a.duplicateNode(node.id), off: many }, "-", {
    label: many ? `Move ${ids.length} to Trash` : "Move to Trash",
    keys: "Delete",
    danger: true,
    run: () => void a.trashNodes(ids),
  });
  return out;
}
export const pick = (id: number) => {
  if (!get().sel.includes(id)) set({ sel: [id] });
};
