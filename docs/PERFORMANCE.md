# Performance

Measured on 24 December 2026 in the **release** program of a build before 0.1.0, on one PC (16 logical processors, Windows 11) that was also compiling other software. Typing was measured with every processor at 100%. The job was measured several times under different load, so ranges are given. Repeat with `tools/measure.ps1`, `tools/job.mjs` and `tools/typing.mjs`.

## Typing

A novel of 321,341 words (*Middlemarch*) shown as one text, 388 keys typed in the middle.

| | Budget | Median | 95% | 99% | Worst |
|---|---|---|---|---|---|
| Key to painted letter | 16 ms, 33 ms at worst | 6.9 ms | 12.4 ms | 14.8 ms | 37.0 ms |
| Frame while typing | 16.7 ms | 8.3 ms | 8.4 ms | 8.5 ms | 41.7 ms |
| Frame while scrolling | 16.7 ms | 8.3 ms | 8.5 ms | 8.5 ms | 8.6 ms |

One key in 388 went past the worst case budget. In a development build, a single scene of 300,000 words, which nobody should have, took 32 ms (median) and 48 ms (99%).

## One whole job

*A Study in Scarlet* and *The Sign of the Four* as one Markdown file, 86,480 words.

| Step | Budget | Time |
|---|---|---|
| Read the file and show the chapters | 2 s | 0.1 s |
| Make the book and show the text | 2 s | 0.3 to 1.3 s |
| Find the names | 2 s | 0.2 to 0.3 s |
| Add 31 names and check every sentence for slips | 2 s | 0.2 to 0.4 s |
| Manuscript as Word file | 2 s | 0.1 s |
| Match the editor's copy with the book, 1,578 paragraphs | 2 s | 0.1 s |
| E-book | 2 s | under 0.1 s |
| **Set about 290 print pages the first time** | **5 s** | **1.8 s in the last run; 9 to 18 s with every processor at 100%** (3.7 s of the program's own processor time) |
| Print PDF, when its pages are already set | 2 s | 0.1 to 0.2 s |
| Print PDF in a design not set yet | 5 s | 1.4 s in the last run, 8 to 11 s at 100% load |

Setting the pages goes over budget when the PC is fully loaded. It runs beside the interface, so writing goes on, and the pages are kept until the text or design changes.

## Start and memory

| | Budget | Measured |
|---|---|---|
| Very first start, window on screen | 3 s | 0.98 s |
| Later starts | 1.5 s | 0.76, 0.48 and 0.42 s |
| Idle memory, private, program and web view together | 250 MB | 91 MB (the program alone: 7 MB) |
| Installer | 30 MB | 18.1 MB |

## Saving

`tests/crash.rs`: 40 kills, no confirmed save lost. `tools/kill_typing.mjs`: 6 kills of the real app in the middle of a word, at most 0.77 s of typing lost, nothing out of order.
