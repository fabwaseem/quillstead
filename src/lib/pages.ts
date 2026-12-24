// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import type { Design } from "./ipc";

const SIZES: Record<string, [number, number]> = {
  "4.25x6.87": [4.25, 6.87],
  "5x8": [5, 8],
  "5.06x7.81": [5.06, 7.81],
  "5.25x8": [5.25, 8],
  "5.5x8.5": [5.5, 8.5],
  "6x9": [6, 9],
  a5: [5.827, 8.268],
  "6.14x9.21": [6.14, 9.21],
  "6.69x9.61": [6.69, 9.61],
};
/** Same estimate the typesetter starts from, before the book has been laid out. */
export function wordsPerPage(d: Design): number {
  const [w, h] = SIZES[d.trim] ?? [5.5, 8.5];
  return w * h * 6.6;
}
/** 0.0025 in a page: the usual cream paper. */
export const spineMm = (pages: number) => Math.round(pages * 0.635) / 10;
