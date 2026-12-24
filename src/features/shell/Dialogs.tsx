// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { useApp } from "@/app/store";
import { Backups, Recovery, Rescue } from "@/features/backups/Backups";
import { Compare, SnapshotAll } from "@/features/backups/Compare";
import { ImportDialog } from "@/features/import/ImportDialog";
import { Returned } from "@/features/import/Returned";
import { SettingsDialog } from "@/features/settings/Settings";
import { Confirm, Details, GoalsDialog, NewBook, Shortcuts } from "./Small";

export function Dialogs() {
  const d = useApp((s) => s.dialog);
  if (!d) return null;
  switch (d.type) {
    case "settings":
      return <SettingsDialog tab={d.tab} />;
    case "shortcuts":
      return <Shortcuts />;
    case "backups":
      return <Backups />;
    case "import":
      return <ImportDialog path={d.path} here={d.here} />;
    case "returned":
      return <Returned path={d.path} />;
    case "new-book":
      return <NewBook />;
    case "details":
      return <Details />;
    case "goals":
      return <GoalsDialog />;
    case "snapshot-all":
      return <SnapshotAll />;
    case "compare":
      return <Compare id={d.id} other={d.other} title={d.title} />;
    case "rescue":
      return <Rescue path={d.path} uid={d.uid} title={d.title} reason={d.reason} />;
    case "recovery":
      return <Recovery items={d.items} />;
    case "confirm":
      return <Confirm d={d} />;
  }
}
