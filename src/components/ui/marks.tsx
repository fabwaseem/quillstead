// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
/** Drawings made for this program: the candle, the app mark and the spine on the shelf. */
export function Mark({ size = 20 }: { size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" aria-hidden="true">
      <path d="M12 1.6c2.1 2.3 3 3.8 3 5.200a3 3 0 0 1-6 0c0-1.4.9-2.9 3-5.200z" fill="var(--flame)" />
      <path d="M10 10.600h4V17h-4z" fill="var(--ink-2)" />
      <path d="M2.5 17h19v5.200h-19z" fill="var(--moss)" />
      <path d="M5 18.500h16.500v2.200H5z" fill="var(--leaf-a)" />
    </svg>
  );
}

/** Burns with today's words: the taper is what is left of the goal, the flame is lit once you begin. */
export function Candle({ part, lit, height = 20 }: { part: number; lit: boolean; height?: number }) {
  const left = Math.round(11 * (1 - Math.min(1, part))) + 2;
  return (
    <svg width={(height * 12) / 22} height={height} viewBox="0 0 12 22" aria-hidden="true">
      <rect x="3.5" y={19 - left} width="5" height={left} rx="0.6" fill="var(--leaf-b)" stroke="var(--line-strong)" strokeWidth="0.7" />
      <path d="M1 19h10v1.800H1z" fill="var(--ink-2)" />
      {lit && (
        <path
          d="M6 0.800c1.5 1.7 2.2 2.8 2.2 3.900a2.2 2.2 0 0 1-4.4 0C3.8 3.6 4.5 2.5 6 .8z"
          transform={`translate(0 ${12 - left})`}
          fill="var(--flame)"
        />
      )}
    </svg>
  );
}
