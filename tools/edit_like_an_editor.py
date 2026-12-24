# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 Waseem Anjum
"""Changes an exported manuscript the way an editor does in Word: one tracked change, one plain edit, one comment.
Usage: python -I tools/edit_like_an_editor.py in.docx out.docx"""
import re
import sys
import zipfile

src, out = sys.argv[1:3]
z = zipfile.ZipFile(src)
files = {n: z.read(n) for n in z.namelist()}
d = files["word/document.xml"].decode("utf8")
by = 'w:author="Mara Editor" w:date="2026-01-05T10:00:00Z"'


def run(t):
    return f'<w:r><w:t xml:space="preserve">{t}</w:t></w:r>'


def swap(line, new):
    global d
    old = run(line)
    assert old in d, line
    d = d.replace(old, new, 1)


# Tracked: walked becomes strode.
swap(
    "She walked to the door and opened it.",
    run("She ")
    + f'<w:del w:id="9001" {by}><w:r><w:delText xml:space="preserve">walked</w:delText></w:r></w:del>'
    + f'<w:ins w:id="9002" {by}>{run("strode")}</w:ins>'
    + run(" to the door and opened it."),
)
# Without tracking: a word goes.
swap("The harbour was very quiet that night.", run("The harbour was quiet that night."))
# A comment.
swap(
    "Nobody had seen the boat leave.",
    '<w:commentRangeStart w:id="77"/>' + run("Nobody had seen the boat leave.") + '<w:commentRangeEnd w:id="77"/><w:r><w:commentReference w:id="77"/></w:r>',
)
files["word/document.xml"] = d.encode("utf8")
c = files["word/comments.xml"].decode("utf8")
files["word/comments.xml"] = c.replace("</w:comments>", f'<w:comment w:id="77" {by} w:initials="ME"><w:p>{run("Who would have?")}</w:p></w:comment></w:comments>').encode("utf8")
with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as o:
    for n, b in files.items():
        o.writestr(n, b)
print(len(re.findall("w:ins ", d)))
