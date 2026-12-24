# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 Waseem Anjum
"""Manuscripts in other programs' formats, for the end-to-end tests. Original text."""
import os, sys, zipfile
from PIL import Image, ImageDraw

out = sys.argv[1]
os.makedirs(out, exist_ok=True)
at = lambda *p: os.path.join(out, *p)

# A hard book: every mark, every kind of note, foreign letters, no titles, very long titles.
long_title = "In Which the Lamplighter’s Youngest Daughter Finds, Against All Advice, the Stair That Nobody Had Swept Since the Flood & What <Was> Under It"
para = "The kettle had gone cold twice before anyone thought to ask where Orla was, and by then the tide had turned and taken the lower path with it, so that the only way round was over the top, through the gorse, in the dark. "
md = [f"# Part One: Low Water\n\n## {long_title}\n\n" + para * 3,
      "“You’re *not* going,” said Bram. “**Not** tonight.” 5 < 6 & 7 > 3; #hash $dollar @at _under_ \\*star\\* [bracket] `tick` ~tilde~.",
      "She went.[^1] Señor Núñez, Łukasz, Ångström, naïve Zoë, “ÆØÅ”, Ελλάδα, Москва, 東京, 😀 and a soft\u00adhyphen.", "***",
      para * 2, "> A letter, set apart.\n>\n> Yours, O.", "## Chapter 2\n\nShort.", "## The Long Way\n\n" + "\n\n".join([para * 2] * 14),
      "# Part Two: High Water\n\n## A Title\n\n1. “Quoted opening.” " + para * 3, "* * *", para, "[^1]: A footnote with *stress*, a < sign and an & too."]
open(at("hard.md"), "w", encoding="utf8").write("\n\n".join(md) + "\n")

W = 'xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"'
p = lambda t, s="", extra="": f'<w:p><w:pPr>{f"""<w:pStyle w:val="{s}"/>""" if s else ""}{extra}</w:pPr>{t}</w:p>'
r = lambda t, pr="": f'<w:r><w:rPr>{pr}</w:rPr><w:t xml:space="preserve">{t}</w:t></w:r>'
body = (p(r("The Salt Road"), "Title") + p(r("One"), "Heading1") + p(r("Ines walked to the ") + r("sea", "<w:i/>") + r(" and did not look back.") + '<w:r><w:footnoteReference w:id="2"/></w:r>')
        + p('<w:commentRangeStart w:id="0"/>' + r("The gate") + '<w:commentRangeEnd w:id="0"/><w:r><w:commentReference w:id="0"/></w:r>' + r(" was "))
        + p('<w:ins w:id="5" w:author="Ed" w:date="2026-01-02T10:00:00Z">' + r("Added words.") + '</w:ins><w:del w:id="6" w:author="Ed" w:date="2026-01-02T10:00:00Z"><w:r><w:delText>Cut words.</w:delText></w:r></w:del>')
        + p(r("* * *"), "", '<w:jc w:val="center"/>') + p(r("A second scene, quite ") + r("bold", "<w:b/>") + r(".")) + p(r("Two"), "Heading1") + p(r("The road ended at a wall of salt.")))
with zipfile.ZipFile(at("Salt Road.docx"), "w", zipfile.ZIP_DEFLATED) as z:
    z.writestr("[Content_Types].xml", '<?xml version="1.0"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>')
    z.writestr("_rels/.rels", '<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties" Target="docProps/core.xml"/></Relationships>')
    z.writestr("docProps/core.xml", '<?xml version="1.0"?><cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>The Salt Road</dc:title><dc:creator>Ada Quill</dc:creator></cp:coreProperties>')
    z.writestr("word/_rels/document.xml.rels", '<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/footnotes" Target="footnotes.xml"/><Relationship Id="rId3" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/comments" Target="comments.xml"/></Relationships>')
    z.writestr("word/styles.xml", f'<?xml version="1.0"?><w:styles {W}><w:style w:type="paragraph" w:styleId="Title"><w:name w:val="Title"/></w:style><w:style w:type="paragraph" w:styleId="Heading1"><w:name w:val="heading 1"/><w:pPr><w:outlineLvl w:val="0"/></w:pPr></w:style></w:styles>')
    z.writestr("word/footnotes.xml", f'<?xml version="1.0"?><w:footnotes {W}><w:footnote w:id="2">{p(r("She did, once."))}</w:footnote></w:footnotes>')
    z.writestr("word/comments.xml", f'<?xml version="1.0"?><w:comments {W}><w:comment w:id="0" w:author="Ed" w:date="2026-01-02T10:00:00Z">{p(r("Which gate?"))}</w:comment></w:comments>')
    z.writestr("word/document.xml", f'<?xml version="1.0" encoding="UTF-8"?><w:document {W}><w:body>{body}</w:body></w:document>')

rtf = lambda t: "{\\rtf1\\ansi\\ansicpg1252\\deff0{\\fonttbl{\\f0 Times New Roman;}}\\f0\\fs24 " + t + "}"
open(at("Harbour.rtf"), "w", encoding="ascii").write(rtf("\\pard\\qc\\b Chapter One\\b0\\par\\pard\\fi720 The harbour smelled of tar and \\i oranges\\i0 .\\par \\'93Caf\\'e9?\\'94 she asked. \\u321?\\'f3d\\'9f.\\par\\page\\pard\\qc\\b Chapter Two\\b0\\par\\pard Rain.\\par"))

s = at("Lantern.scriv")
ids = {"AAAA": ("Dawn", "First light on the \\i lantern\\i0  glass.\\par Nobody spoke."), "BBBB": ("Noon", "The glass was \\b hot\\b0 ."), "CCCC": ("Dusk", "They lit it again."), "DDDD": ("Prices of oil", "Whale oil, 1840.")}
for i, (t, x) in ids.items():
    os.makedirs(os.path.join(s, "Files", "Data", i), exist_ok=True)
    open(os.path.join(s, "Files", "Data", i, "content.rtf"), "w", encoding="ascii").write(rtf(x))
open(os.path.join(s, "Files", "Data", "AAAA", "synopsis.txt"), "w", encoding="utf8").write("The keeper wakes.")
item = lambda i, k, t, kids="", inc="Yes": f'<BinderItem UUID="{i}" Type="{k}"><Title>{t}</Title><MetaData><IncludeInCompile>{inc}</IncludeInCompile></MetaData>{f"<Children>{kids}</Children>" if kids else ""}</BinderItem>'
open(os.path.join(s, "Lantern.scrivx"), "w", encoding="utf8").write('<?xml version="1.0" encoding="UTF-8"?><ScrivenerProject Version="2.0"><Binder>' + item("DR", "DraftFolder", "Manuscript", item("F1", "Folder", "Morning", item("AAAA", "Text", "Dawn") + item("BBBB", "Text", "Noon")) + item("F2", "Folder", "Evening", item("CCCC", "Text", "Dusk"))) + item("RS", "ResearchFolder", "Research", item("DDDD", "Text", "Prices of oil")) + "</Binder></ScrivenerProject>")

im = Image.new("RGB", (1600, 2560), "#33432c")
d = ImageDraw.Draw(im)
d.rectangle((120, 120, 1480, 2440), outline="#dcab52", width=10)
d.ellipse((620, 900, 980, 1500), fill="#dcab52")
im.save(at("cover.jpg"), quality=88)
open(at("broken.docx"), "wb").write(b"PK\x03\x04 not really")
print("fixtures ready in", out)
