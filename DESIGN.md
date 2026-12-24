# Design: a writer's cottage at dusk

The scene: a desk by a small window, an oat-coloured wall, moss outside, one candle. The page is the lit thing in the room; everything else sits in the half dark.

## Signature: the book block
The binder is a real book lying on its side between two moss cloth boards. Every chapter is a sewn gathering, drawn with its page edges, and is as thick as its page count. The chapter being written is pulled out a little and holds an amber ribbon. The foot board states the page count and the spine width in millimetres for the chosen trim size, the number a cover designer asks for.
The same idea carries the start screen (a shelf of spines, each as wide as the book is long) and the writing record (small cottage windows, lit on the evenings you wrote).

## Colour
| Token | Light (late afternoon) | Dark (after sunset) | Use |
|---|---|---|---|
| wall | `#e3dccb` oatmeal | `#25241c` | window, side panels |
| shelf | `#d6cdb8` | `#1d1c16` | title bar, wells |
| page | `#fbf8f0` | `#2c2a21` | the sheet, fields |
| ink | `#2a2a20` | `#e6dec9` | text |
| ink-2 | `#5a5744` | `#b3ab92` | secondary text |
| line | `#c7bda3` | `#434030` | rules |
| moss | `#47562f` | `#a9b886` | selection, primary actions |
| candle | `#7a4604` | `#e9ab50` | the current place, goals, the caret |
| russet | `#97391f` | `#e58f70` | removal, errors |
Dark is brown-green, never blue or teal. Moss turns into the pale side of the leaf there instead of being inverted.

## Type
- **Alegreya** (variable): manuscript, book titles, chapter titles in the binder. It was drawn for novels.
- **Alegreya Sans**: every label, button and field. Small x-height, so the interface base is 15 px, small 13.5 px. Lining tabular figures for data.
- Steps: 12.5 (chips only) / 13.5 / 15 / 17 / 21 / 28. Manuscript 19 px at 1.6, measure 66 characters; the writer can change both.

## Shape and space
4 px grid. Controls 30 px, rows 28 px. Radius 3 px on controls, 5 px on floating surfaces; paper itself has square corners. Rules rather than cards. One shadow, soft and low, only for things that lie on top of something.

## Motion
140 ms for state, 200 ms ease-out for panels, and one longer movement: when you type, the tools dim over 600 ms, and come back at once when the pointer moves. Nothing moves on keystrokes. `prefers-reduced-motion` removes all of it. High-contrast themes keep their own colours: what is chosen gets an outline, charts keep theirs.

## Icons
Phosphor, regular weight, 17 px. The candle, the boards, the ornaments and the app icon are drawn for this app.
