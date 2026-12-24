# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 Waseem Anjum
"""What another PDF engine finds: size of every page, fonts inside, text in order, title."""
import glob, os, sys, fitz

for f in sorted(glob.glob(os.path.join(sys.argv[1], "*.pdf"))):
    d = fitz.open(f)
    sizes = {(round(p.rect.width / 72, 3), round(p.rect.height / 72, 3)) for p in d}
    fonts = {x[3]: x[1] for p in d for x in p.get_fonts()}
    loose = [n for n, ext in fonts.items() if ext in ("n/a", "")]
    text = " ".join(p.get_text() for p in d)
    out = [i + 1 for i, p in enumerate(d) for b in p.get_text("blocks") if b[0] < 0 or b[1] < 0 or b[2] > p.rect.width or b[3] > p.rect.height]
    missing = [w for w in ("Łukasz", "Москва", "東京", "A footnote with", "Yours, O.") if w not in text]
    print(f"{os.path.basename(f):18} {d.page_count} pages {sizes} fonts {len(fonts)} loose {loose} off-page {out} missing {missing} title {d.metadata['title']!r} outline {len(d.get_toc())}")
