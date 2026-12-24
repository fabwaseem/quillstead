// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { changeNode } from "@/app/actions";
import { useApp } from "@/app/store";
import { Choice } from "@/components/ui/controls";
import { STATUSES } from "@/features/binder/menu";
import type { Node } from "@/lib/ipc";

export const LABELS: [string, string, string][] = [
  ["", "No label", ""],
  ["turn", "Turning point", "candle"],
  ["clue", "Clue", "plum"],
  ["place", "Setting", "fern"],
  ["quiet", "Quiet scene", "slate"],
  ["check", "Needs research", "russet"],
];
export const labelOf = (id: string) => LABELS.find((l) => l[0] === id) ?? [id, id, "slate"];

export function PovChoice({ node, bare }: { node: Node; bare?: boolean }) {
  const cast = useApp((s) => s.cast);
  return (
    <Choice
      bare={bare}
      label="Point of view"
      value={String(node.pov ?? 0)}
      options={[["0", "Nobody chosen"], ...cast.filter((e) => e.kind === "character").map((e): [string, string] => [String(e.id), e.name])]}
      onValue={(v) => void changeNode([node.id], { pov: Number(v) })}
    />
  );
}
export const StatusChoice = ({ node, bare }: { node: Node; bare?: boolean }) => (
  <Choice bare={bare} label="Status" value={node.status} options={STATUSES} onValue={(status) => void changeNode([node.id], { status })} />
);
export const LabelChoice = ({ node, bare }: { node: Node; bare?: boolean }) => (
  <Choice
    bare={bare}
    label="Label"
    value={node.label}
    options={LABELS.map(([v, l]) => [v, l])}
    onValue={(label) => void changeNode([node.id], { label })}
  />
);
