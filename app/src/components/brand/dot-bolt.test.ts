import { describe, expect, it } from "vitest"
import { BOLT, boltDots, litDots } from "./dot-bolt-grid"

describe("dot bolt", () => {
  it("F12: lit dots trace one connected bolt and the lit count is constant at every size", () => {
    const counts = [16, 32, 128, 1024].map((size) => boltDots(size).filter((d) => d.lit).length)
    expect(new Set(counts).size).toBe(1)
    expect(counts[0]).toBe(BOLT.join("").split("#").length - 1)

    // Every dot sits on the same fixed grid, whatever the size.
    expect(boltDots(16).length).toBe(BOLT.length * BOLT[0].length)

    // The lit cells form one 4-connected shape running from the top row to the bottom row.
    const lit = litDots()
    const key = (c: { col: number; row: number }) => `${c.col},${c.row}`
    const set = new Set(lit.map(key))
    const seen = new Set([key(lit[0])])
    const todo: { col: number; row: number }[] = [lit[0]]
    while (todo.length) {
      const { col, row } = todo.pop()!
      for (const n of [{ col: col + 1, row }, { col: col - 1, row }, { col, row: row + 1 }, { col, row: row - 1 }]) {
        if (set.has(key(n)) && !seen.has(key(n))) {
          seen.add(key(n))
          todo.push(n)
        }
      }
    }
    expect(seen.size).toBe(lit.length)
    expect(lit.some((c) => c.row === 0)).toBe(true)
    expect(lit.some((c) => c.row === BOLT.length - 1)).toBe(true)
    // A bolt leans: its top is right of its bottom.
    const meanCol = (row: number) => {
      const r = lit.filter((c) => c.row === row)
      return r.reduce((a, c) => a + c.col, 0) / r.length
    }
    expect(meanCol(0)).toBeGreaterThan(meanCol(BOLT.length - 1))
  })
})
