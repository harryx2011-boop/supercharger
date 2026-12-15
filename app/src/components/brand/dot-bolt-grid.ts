// Supercharger's mark: the energy bolt on a fixed LED grid of equal dots (plan Q63).
// Pure so the component, the favicon script and the F12 test (dot-bolt.test.ts) share one grid.
// The grid never changes with size: only the pitch does, so a 16 px favicon and a
// 1024 px app icon light the same dots.
export const BOLT = [
  "...####",
  "..####.",
  ".####..",
  "#######",
  "...###.",
  "..###..",
  "..##...",
  ".##....",
  ".#.....",
]

export type Dot = { col: number; row: number; cx: number; cy: number; r: number; lit: boolean }

/** Every grid cell, lit or not, laid out in a size x size box (dot = 72% of the pitch). */
export function boltDots(size: number): Dot[] {
  const rows = BOLT.length
  const cols = BOLT[0].length
  const pitch = size / Math.max(rows, cols)
  const ox = (size - cols * pitch) / 2
  const oy = (size - rows * pitch) / 2
  return BOLT.flatMap((line, row) =>
    [...line].map((ch, col) => ({
      col,
      row,
      cx: ox + (col + 0.5) * pitch,
      cy: oy + (row + 0.5) * pitch,
      r: pitch * 0.36,
      lit: ch === "#",
    })),
  )
}

/** The lit cells only, in reading order (top row first). */
export const litDots = () => boltDots(1).filter((d) => d.lit)

/** How many of `n` meter dots light for `value` of `max` (rounded, clamped). */
export function meterLit(value: number, max: number, n: number) {
  if (!Number.isFinite(value) || max <= 0) return 0
  return Math.max(0, Math.min(n, Math.round((value / max) * n)))
}
