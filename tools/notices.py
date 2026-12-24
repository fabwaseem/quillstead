# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 Waseem Anjum
"""Write THIRD-PARTY.md from what is really shipped: Rust crates, npm packages and fonts."""
import collections, glob, hashlib, json, os, re, subprocess, sys

TARGETS = ["x86_64-pc-windows-msvc", "x86_64-unknown-linux-gnu", "x86_64-apple-darwin", "aarch64-apple-darwin"]
parts = {}
for target in TARGETS:
    run = subprocess.run(["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", target], cwd="src-tauri", capture_output=True, check=True)
    meta = json.loads(run.stdout)
    packages = {p["id"]: p for p in meta["packages"]}
    nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
    seen, todo = set(), [meta["resolve"]["root"]]
    while todo:
        i = todo.pop()
        if i in seen:
            continue
        seen.add(i)
        todo += [d["pkg"] for d in nodes[i]["deps"] if any(k["kind"] is None for k in d["dep_kinds"])]
    parts |= {i: p for i, p in packages.items() if i in seen and i != meta["resolve"]["root"]}
items = [(p["name"], p["version"], p["license"], os.path.dirname(p["manifest_path"])) for p in parts.values()]
npm = json.loads(subprocess.run("pnpm licenses list --prod --json", shell=True, capture_output=True, check=True).stdout)
for kind, ps in npm.items():
    items += [(p["name"], ", ".join(p["versions"]), kind, p["paths"][0]) for p in ps]
fonts = json.load(open("package.json", encoding="utf8"))["devDependencies"]
for name in fonts:
    if name.startswith("@expo-google-fonts/"):
        d = f"node_modules/{name}"
        items.append((name, json.load(open(d + "/package.json", encoding="utf8"))["version"], "OFL-1.1" + " (font), MIT (package)", d))
# Licences that may be combined with AGPL-3.0-only. Anything else has to be looked at by a person.
FINE = {"MIT", "MIT-0", "Apache-2.0", "Apache-2.0 WITH LLVM-exception", "BSD-2-Clause", "BSD-3-Clause", "ISC", "Zlib", "0BSD", "Unicode-3.0", "Unicode-DFS-2016", "CC0-1.0", "Unlicense", "BSL-1.0", "MPL-2.0", "OFL-1.1", "bzip2-1.0.6"}
def fine(expression):
    """An SPDX expression is fine if one side of each OR is, and both sides of each AND."""
    e = re.sub(r"\s+", " ", (expression or "").replace("/", " OR ")).strip()
    def part(t):
        depth, cuts = 0, []
        for word in (" OR ", " AND "):
            depth = 0
            for k, c in enumerate(t):
                depth += (c == "(") - (c == ")")
                if depth == 0 and t.startswith(word, k):
                    cuts = [t[:k], t[k + len(word):]]
                    return (any if word == " OR " else all)(part(x) for x in cuts)
        t = t.strip()
        return part(t[1:-1]) if t.startswith("(") and t.endswith(")") else t in FINE
    return bool(e) and part(e)
bad = [i[:3] for i in items if not fine(i[2].replace(" (font), MIT (package)", ""))] if all(i[2] for i in items) else [i[:3] for i in items if not i[2]]
if bad:
    sys.exit(f"Licences to look at: {bad}")
texts, users, bare = {}, collections.defaultdict(list), []
for name, version, kind, d in sorted(items):
    found = [f for f in glob.glob(d + "/*") if os.path.isfile(f) and re.search(r"licen[cs]e|copying|notice|copyright|unlicense", os.path.basename(f), re.I) and not f.endswith((".rs", ".js", ".html"))]
    for f in found:
        t = open(f, encoding="utf8", errors="replace").read().strip()
        k = hashlib.sha1(re.sub(r"\s+", " ", t).encode()).hexdigest()
        texts[k] = t
        users[k].append(f"{name} {version}")
    if not found:
        bare.append(f"{name} {version} ({kind})")
out = ["# Third-party software", "", "Quillstead is built with the software below. Each part keeps its own licence. Quillstead itself is under AGPL-3.0-only, see LICENSE. The list also covers parts that only a macOS or Linux build would contain.", "",
       "The licence text of typst-assets also covers fonts of that package which are not built into Quillstead, among them NewCM10-Regular under the GPL; of its fonts only the Foxit ones are inside. "
"The hyphenation patterns inside hypher come from many authors. Most are under MIT, BSD, MPL or similar terms, or offer them as a choice. The Slovak ones are under the GPL, version 2 or later. "
       "Those for Afrikaans, Catalan, Dutch, Georgian, Greek, Icelandic, Kurmanji, Russian, Serbian, Swedish, Turkish and Ukrainian are only under the LaTeX Project Public License (LPPL). Their own statements are at the end of this file.", "",
       "Quillstead contains no spelling dictionary. On Windows the system checks it.", "",
       "Pages are set with **Typst** (Apache-2.0), used as a library and unmodified. The sample book is *The Secret Garden* by Frances Hodgson Burnett (1911), in the public domain.", "",
       "Crates under MPL-2.0 are used unmodified. Their source is at https://crates.io under the names and versions listed.", "", "## Parts", ""]
out += [f"- {n} {v}: {k}" for n, v, k, _ in sorted(items)]
if bare:
    out += ["", "These packages publish no separate licence file; the licence named above applies: " + ", ".join(bare) + "."]
out += ["", "## Licence texts"]
for k, t in sorted(texts.items(), key=lambda x: -len(users[x[0]])):
    out += ["", "### " + ", ".join(users[k]), "", "```text", t.replace("```", "'''"), "```"]
out += ["", "## Hyphenation patterns", "", "```text", open("src-tauri/licences/hyphenation-patterns.txt", encoding="utf8").read().replace("```", "'''").strip(), "```"]
open("THIRD-PARTY.md", "w", encoding="utf8", newline="\n").write("\n".join(out) + "\n")
print(len(items), "parts,", len(texts), "texts,", len(bare), "without a file,", os.path.getsize("THIRD-PARTY.md") // 1024, "KB")
