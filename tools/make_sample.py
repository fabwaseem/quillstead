# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 Waseem Anjum
"""Builds src-tauri/resources/sample.json from the public domain text of The Secret Garden (1911).
Scene breaks, synopses, cast notes and story dates were written for Quillstead."""
import json, re, sys
sys.path.insert(0, "tools")
from para import chs

M, C, D = 1, 2, 3  # points of view: Mary, Colin, Archibald Craven = 9
S = {  # chapter: [(start of the first paragraph, title, synopsis, pov, date, label)]
 1: [(None, "The bungalow", "Cholera empties the house in India. Nobody remembers the child.", M, "1905-05-02", ""), ("When she awakened she lay and stared", "The little snake", "Mary waits in the silence until two officers find her.", M, "1905-05-04", "turn")],
 2: [(None, "Quite contrary", "The clergyman’s children give Mary her name, and she hears of an uncle on a moor.", M, "1905-05-20", ""), ("Mary sat in her corner of the railway carriage", "Mrs. Medlock explains", "A hundred locked rooms, a crooked back, and a dead wife who loved roses.", M, "1906-01-15", "")],
 3: [(None, "Thwaite station", "Rain, lamplight and a brougham. Mrs. Medlock sleeps.", M, "1906-01-15", ""), ("On and on they drove through the darkness", "Across the moor", "The moor sounds like a sea. Mary decides she does not like it.", M, "1906-01-15", "place")],
 4: [(None, "A maid who talks back", "Martha is astonished that Mary cannot dress herself.", M, "1906-01-16", ""), ("After she was gone Mary turned down the walk", "The garden with no door", "Ben Weatherstaff, a robin, and the first time Mary knows she is lonely.", M, "1906-01-16", "turn")],
 5: [(None, "Fresh air and porridge", "Days alike, and an appetite. Why did Mr. Craven hate the garden?", M, "1906-01-24", ""), ("She had made Martha stay with her", "Someone crying", "The wind does not explain that sound.", M, "1906-01-24", "clue")],
 6: [(None, "A hundred rooms", "Rain all day, so Mary explores the house.", M, "1906-01-25", "place"), ("In all her wanderings through the long corrido", "The tapestry door", "The crying again, and Mrs. Medlock with her keys.", M, "1906-01-25", "clue")],
 7: [(None, "The robin digs", "Blue sky over the moor. Fresh earth, and something in it like a ring.", M, "1906-01-28", "turn")],
 8: [(None, "A skipping-rope", "Mother sends twopence worth of kindness.", M, "1906-01-29", ""), ("It was plain that there was not a great deal o", "The wind lifts the ivy", "The robin shows the way, and the key turns.", M, "1906-01-29", "turn")],
 9: [(None, "Grey roses", "Ten years without anyone. Is it all quite dead?", M, "1906-01-29", "place"), ("Then she ran lightly across the grass", "Pale green points", "Mary weeds without knowing how, and asks for a little spade.", M, "1906-01-29", "")],
 10: [(None, "Friends with Ben", "A week of digging and one old man’s roses.", M, "1906-02-06", ""), ("There was a laurel-hedged walk", "The boy under the tree", "Dickon pipes to a squirrel. Mary gives her secret away.", M, "1906-02-06", "turn")],
 11: [(None, "Wick", "Dickon cuts the bark and finds green.", M, "1906-02-06", ""), ("Then Mary told him about Basil", "Not a tidy garden", "They agree to keep it wild. He promises, like a missel thrush.", M, "1906-02-06", "")],
 12: [(None, "Sent for", "Mr. Craven wants to see his ward before he goes abroad.", M, "1906-02-06", ""), ("When she went out and closed the door", "A bit of earth", "She asks for the only thing she wants, and he remembers someone.", M, "1906-02-06", "turn")],
 13: [(None, "Rain at midnight", "Mary takes her candle and follows the crying.", M, "1906-02-06", "clue"), ("But it was too late to be careful", "The boy in the bed", "Colin Craven thinks she may be a ghost.", M, "1906-02-06", "turn")],
 14: [(None, "Martha in tears", "She will lose her place if it is found out.", M, "1906-02-07", ""), ("There were some big books on a table", "The young Rajah", "Dr. Craven walks in on two children laughing.", M, "1906-02-07", "")],
 15: [(None, "A week of rain", "Colin, picture books and the garden Mary will not quite admit to.", M, "1906-02-14", ""), ("When she had reached the place where the door", "Captain the fox", "Sun at last. Dickon is there first, and so is the robin’s mate.", M, "1906-02-15", "")],
 16: [(None, "Late for tea", "The garden wins. Colin is furious.", M, "1906-02-15", ""), ("Mary went back to her room not feeling at all", "A box from uncle", "Books, games, and a change of mind.", M, "1906-02-15", "")],
 17: [(None, "A tantrum", "Someone has to shout back. Mary does.", M, "1906-02-15", "turn")],
 18: [(None, "Creatures and their charm", "Dickon thinks Colin should be out of doors.", M, "1906-02-16", ""), ("There was so much to talk about", "Telling him", "Can I trust you? There is a door, under the ivy.", M, "1906-02-16", "turn")],
 19: [(None, "Dr. Craven is puzzled", "A patient who wants fresh air.", C, "1906-02-16", ""), ("That night Colin slept without once awakening", "It has come", "Mary throws the window open and lets the spring in.", C, "1906-02-17", ""), ("When Colin was on his sofa and the breakfast", "Dickon’s lamb", "A fox, a crow, two squirrels and a newborn lamb come to call.", C, "1906-02-17", "")],
 20: [(None, "Orders for the gardeners", "The Long Walk must be empty at two o’clock.", C, "1906-02-24", ""), ("It was perhaps well he had been prepared", "Through the door", "Colin looks round, and says he will live for ever.", C, "1906-02-24", "turn")],
 21: [(None, "The afternoon", "White blossom, a bee, and one dead tree they do not explain.", C, "1906-02-24", "place"), ("In the midst of this stillness it was rather s", "A face over the wall", "Ben Weatherstaff asks about crooked legs. Colin stands up.", C, "1906-02-24", "turn")],
 22: [(None, "A rose in a pot", "Colin plants it standing, before the sun goes down.", C, "1906-02-24", "")],
 23: [(None, "Nobody must know", "A plan to be well in secret.", C, "1906-02-25", ""), ("The next morning when they went to the secret", "The experiment", "Chanting in a circle, with a fox. It walks all the way round.", C, "1906-03-10", "")],
 24: [(None, "Two pails of milk", "Dickon tells his mother, who feeds the conspirators.", D, "1906-03-20", ""), ("When Dr. Craven came that morning", "Play acting", "It is hard to look ill with a double chin coming.", C, "1906-03-28", "")],
 25: [(None, "Eggs in the nest", "The robin worries about a boy who falls down so often.", 0, "1906-04-12", ""), ("But even on wet days it could not be said that", "The curtain", "Rain, the portrait gallery, and his mother’s laughing face.", C, "1906-04-20", "clue")],
 26: [(None, "The Doxology", "I’m well. I’m well!", C, "1906-06-05", ""), ("Colin was looking across the garden", "Mother", "Susan Sowerby comes through the ivy in a blue cloak.", C, "1906-06-05", "turn")],
 27: [(None, "In the Tyrol", "A man looks at a stream, and something in him wakes.", 9, "1906-06-05", ""), ("As the golden summer changed into the deep gol", "Come home", "A dream at Lake Como and a letter from Yorkshire.", 9, "1906-09-10", "turn"), ("When he arrived at the Manor", "Across the lawn", "Voices behind the ivy, running feet, and the door flies open.", 9, "1906-09-14", "turn")],
}
TITLES = ["There Is No One Left", "Mistress Mary Quite Contrary", "Across the Moor", "Martha", "The Cry in the Corridor", "“There Was Someone Crying—There Was!”", "The Key to the Garden", "The Robin Who Showed the Way", "The Strangest House Anyone Ever Lived In", "Dickon", "The Nest of the Missel Thrush", "“Might I Have a Bit of Earth?”", "“I Am Colin”", "A Young Rajah", "Nest Building", "“I Won’t!” Said Mary", "A Tantrum", "“Tha’ Munnot Waste No Time”", "“It Has Come!”", "“I Shall Live Forever—and Ever—and Ever!”", "Ben Weatherstaff", "When the Sun Went Down", "Magic", "“Let Them Laugh”", "The Curtain", "“It’s Mother!”", "In the Garden"]
PARTS = [("Misselthwaite", range(1, 9)), ("The Garden", range(9, 19)), ("Magic", range(19, 28))]
STATUS = lambda n: "final" if n < 15 else "revised" if n < 22 else "draft"

parts = []
for title, rng in PARTS:
    cs = []
    for n in rng:
        ps = chs[n - 1][1][1:]
        cuts = [0]
        for (start, *_r) in S[n][1:]:
            at = next((i for i, p in enumerate(ps) if p.startswith(start)), None)
            assert at, (n, start)
            cuts.append(at)
        scenes = []
        for k, (_, t, syn, pov, date, label) in enumerate(S[n]):
            body = ps[cuts[k]: cuts[k + 1] if k + 1 < len(cuts) else None]
            scenes.append(dict(title=t, synopsis=syn, pov=pov, date=date, label=label, status=STATUS(n), text=body))
        cs.append(dict(title=TITLES[n - 1], scenes=scenes))
    parts.append(dict(title=title, chapters=cs))

def e(id, kind, name, aliases, color, summary, notes="", fields=(), pos=0):
    return dict(id=id, kind=kind, name=name, aliases=aliases, color=color, summary=summary, notes=notes, fields=list(fields), pos=pos)
cast = [
 e(1, "character", "Mary Lennox", ["Mary", "Mistress Mary"], "moss", "Ten, sallow and cross. Nobody has ever told her a story.", "Her voice softens a little in every chapter, and she starts to borrow Yorkshire words from Martha by the middle of the book.", [["Age", "Ten"], ["Wants", "A place that is hers"], ["Hides", "That she is lonely"]], 0),
 e(2, "character", "Colin Craven", ["Colin", "Master Colin", "Rajah"], "candle", "The boy behind the tapestry door, sure he is going to die.", "Commands first and asks later. When he forgets to be ill he talks faster.", [["Age", "Ten"], ["Eyes", "Agate grey, his mother’s"], ["Wants", "To live for ever"]], 1),
 e(3, "character", "Dickon", ["Dickon Sowerby"], "fern", "Twelve. Knows every creature on the moor by its first name.", "", [["Age", "Twelve"], ["Eyes", "Brown"], ["Always has", "A wooden pipe"]], 2),
 e(4, "character", "Martha", [], "rose", "Housemaid, Dickon’s sister. Says what she thinks.", "", [], 3),
 e(5, "character", "Mrs. Medlock", ["Medlock"], "slate", "Keeps the house, the keys and the secret.", "", [], 4),
 e(6, "character", "Ben Weatherstaff", ["Weatherstaff", "Ben"], "bark", "Old gardener with a sharp tongue and a ladder.", "", [], 5),
 e(7, "character", "Susan Sowerby", ["Mrs. Sowerby", "Mother"], "gold", "Fourteen mouths to feed and still sends milk.", "", [], 6),
 e(8, "character", "Dr. Craven", [], "plum", "Next in line for the Manor, and careful not to say so.", "", [], 7),
 e(9, "character", "Archibald Craven", ["Mr. Craven", "Archibald"], "slate", "Travels so that he need not remember.", "", [], 8),
 e(10, "place", "Misselthwaite Manor", ["Misselthwaite", "the Manor"], "slate", "Six hundred years old, a hundred rooms, most of them locked.", "", [], 0),
 e(11, "place", "The secret garden", ["secret garden"], "moss", "Shut for ten years. Walls, standard roses, one broken bough.", "", [["Key", "Buried by the flower bed"], ["Door", "Under the ivy on the Long Walk"]], 1),
 e(12, "place", "The moor", ["moor"], "plum", "Gorse, heather and a wind that wuthers.", "", [], 2),
 e(13, "thread", "The robin", ["robin"], "russet", "Shows Mary the key, then the door, then raises a family.", "", [], 0),
 e(14, "thread", "The crying", ["crying"], "slate", "Heard three times before Mary follows it.", "", [], 1),
 e(15, "thread", "Magic", ["Magic"], "candle", "First a word, then an experiment, then simply what happens.", "", [], 2),
]
out = dict(
 book=dict(title="The Secret Garden", subtitle="", author="Frances Hodgson Burnett", series="", seriesNumber="", publisher="", year="1911", language="en-GB", isbnPrint="", isbnEbook="", description="A cross, lonely girl is sent to a house on the Yorkshire moor, where a garden has been locked for ten years.", rights="First published in 1911. This text is in the public domain.\nThis sample edition was made with Quillstead. Scene divisions, synopses and notes were added for the sample.", contact="", legalName="", sample=True),
 goals=dict(daily=500, total=90000, deadline="", rest=[0], session=0),
 design=dict(theme="hearth", trim="5.5x8.5"),
 front=[dict(role="title", title="Title page", text=[""]), dict(role="copyright", title="Copyright", text=[""]), dict(role="contents", title="Contents", text=[""])],
 parts=parts,
 back=[dict(role="author", title="About the author", text=["Frances Hodgson Burnett was born in Manchester in 1849 and moved to Tennessee as a girl. She wrote _Little Lord Fauntleroy_ and _A Little Princess_ before a walled rose garden in Kent gave her the idea for this book. She died in 1924."])],
 notes=[dict(role="", title="About this sample", text=["This is a sample book. Change anything you like: it is your own copy, and you can delete it from the shelf at any time.", "The novel is _The Secret Garden_ by Frances Hodgson Burnett, published in 1911 and now in the public domain. The scene divisions, synopses, story dates, cast notes and writing record were made up for the sample.", "One slip was planted for you to find. The cast list says that Dickon has brown eyes. Open Continuity and see what the text says."]), dict(role="", title="Yorkshire words", text=["_Wick_: alive, lively.", "_Wutherin’_: the hollow roar of wind round a house.", "_Graidely_: fine, proper.", "_Nowt o’ th’ soart_: nothing of the kind."])],
 cast=cast,
 links=[[14, 13, 1], [13, 27, 1], [2, 5, 2], [2, 6, 2], [9, 26, 2]],
)
json.dump(out, open("src-tauri/resources/sample.json", "w", encoding="utf8"), ensure_ascii=False, separators=(",", ":"))
print(sum(len(s["text"]) for p in parts for c in p["chapters"] for s in c["scenes"]), "paragraphs,", sum(len(c["scenes"]) for p in parts for c in p["chapters"]), "scenes")
