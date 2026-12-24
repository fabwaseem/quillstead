// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
// Checks that every hand-written source file starts with the licence header. With --write it adds the missing ones.
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { extname, join } from "node:path";

const LINES = ["SPDX-License-Identifier: AGPL-3.0-only", "Copyright (C) 2026 Waseem Anjum"];
const STYLE = {
  ".rs": "//",
  ".ts": "//",
  ".tsx": "//",
  ".js": "//",
  ".mjs": "//",
  ".py": "#",
  ".ps1": "#",
  ".sh": "#",
  ".css": "/*",
  ".html": "<!--",
};
const SKIP = new Set(["node_modules", "target", "dist", "gen", "release", "icons", "resources"]);
const end = { "/*": " */", "<!--": " -->" };

function* files(dir) {
  for (const e of readdirSync(dir, { withFileTypes: true })) {
    if (e.name.startsWith(".") || SKIP.has(e.name)) continue;
    const p = join(dir, e.name);
    if (e.isDirectory()) yield* files(p);
    else if (STYLE[extname(e.name)]) yield p;
  }
}

const missing = [];
let seen = 0;
for (const f of files(".")) {
  seen++;
  const text = readFileSync(f, "utf8");
  const c = STYLE[extname(f)];
  const head = `${LINES.map((l) => `${c} ${l}${end[c] ?? ""}`).join("\n")}\n`;
  // A shebang or a doctype has to stay on the first line.
  const first = /^(#!(?!\[)|<!doctype)[^\n]*\n/i.exec(text)?.[0] ?? "";
  if (text.slice(first.length).startsWith(head)) continue;
  missing.push(f);
  if (process.argv.includes("--write")) writeFileSync(f, first + head + text.slice(first.length));
}
if (process.argv.includes("--write")) console.log(`${missing.length} of ${seen} files got a header`);
else if (missing.length) {
  console.error(`No licence header in:\n${missing.join("\n")}`);
  process.exit(1);
} else console.log(`${seen} files, all with a licence header`);
