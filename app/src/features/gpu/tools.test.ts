import { describe, expect, it } from "vitest"
import { appliedSummary } from "./tools"

const stock = { powerLimitW: 215, stockLimitW: 215, coreOffsetMhz: 0, memOffsetMhz: 0, fanAuto: true, curveDeltas: 0 }

describe("GPU applied banner", () => {
  it("S1: says stock when nothing differs from the card's defaults", () => {
    expect(appliedSummary(stock)).toEqual({ stock: true, parts: [] })
  })

  it("S2: names each change from stock in plain words", () => {
    const s = appliedSummary({ ...stock, powerLimitW: 240, coreOffsetMhz: 90, memOffsetMhz: -200, fanAuto: false, curveDeltas: 3 })
    expect(s.stock).toBe(false)
    expect(s.parts).toEqual(["Power 240 W (stock 215 W)", "Core +90 MHz", "Memory -200 MHz", "Fan on your curve", "3 curve points changed"])
  })
})
