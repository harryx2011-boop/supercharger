import { describe, expect, it } from "vitest"
import { railTarget } from "./railKeys"

describe("rail keyboard", () => {
  it("S2: ArrowDown moves one row and wraps from the last to the first", () => {
    expect(railTarget("ArrowDown", 0, 9)).toBe(1)
    expect(railTarget("ArrowDown", 8, 9)).toBe(0)
  })

  it("S2: ArrowUp moves one row and wraps from the first to the last", () => {
    expect(railTarget("ArrowUp", 4, 9)).toBe(3)
    expect(railTarget("ArrowUp", 0, 9)).toBe(8)
  })

  it("S2: Home and End jump to the first and last row", () => {
    expect(railTarget("Home", 5, 9)).toBe(0)
    expect(railTarget("End", 2, 9)).toBe(8)
  })

  it("S2: with no row focused yet, ArrowDown lands on the first and ArrowUp on the last", () => {
    expect(railTarget("ArrowDown", -1, 9)).toBe(0)
    expect(railTarget("ArrowUp", -1, 9)).toBe(8)
  })

  it("S2: other keys, Enter included, are left to the button", () => {
    expect(railTarget("Enter", 3, 9)).toBeNull()
    expect(railTarget("a", 3, 9)).toBeNull()
    expect(railTarget("ArrowDown", 0, 0)).toBeNull()
  })
})
