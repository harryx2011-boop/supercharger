import { describe, expect, it } from "vitest"
import { capAt, dragPoint, type CurvePoint } from "./curve-math"

const curve: CurvePoint[] = [
  { uv: 700000, khz: 1200000, deltaKhz: 0 },
  { uv: 800000, khz: 1500000, deltaKhz: 0 },
  { uv: 900000, khz: 1800000, deltaKhz: 0 },
  { uv: 1000000, khz: 1950000, deltaKhz: 0 },
]
const limits = { binKhz: 15000, minDeltaKhz: -1000000, maxDeltaKhz: 1000000 }

describe("curve math", () => {
  it("S8: drags one point by a snapped bin", () => {
    const out = dragPoint(curve, 1, 20000, limits)
    expect(out[1]).toEqual({ uv: 800000, khz: 1515000, deltaKhz: 15000 })
    expect(out.filter((_, i) => i !== 1)).toEqual(curve.filter((_, i) => i !== 1))
    expect(dragPoint(curve, 1, 5_000_000, limits)[1].deltaKhz).toBe(1000000)
  })

  it("S9: caps points above the chosen voltage", () => {
    const out = capAt(curve, 800000, limits)
    expect(out.slice(0, 2)).toEqual(curve.slice(0, 2))
    expect(out[2].khz).toBe(1500000)
    expect(out[3].khz).toBe(1500000)
    expect(out[2].deltaKhz).toBe(-300000)
    expect(out[3].deltaKhz).toBe(-450000)
  })

  it("S9: a cap is snapped to the bin and clamped to the offset range, like the service writes it", () => {
    const tight = { binKhz: 15000, minDeltaKhz: -990000, maxDeltaKhz: 990000 }
    const odd: CurvePoint[] = [
      { uv: 700000, khz: 1200000, deltaKhz: 0 },
      { uv: 800000, khz: 1507000, deltaKhz: 0 },
      { uv: 1100000, khz: 2400000, deltaKhz: 0 },
    ]
    const out = capAt(odd, 700000, tight)
    expect(out[1]).toEqual({ uv: 800000, khz: 1207000, deltaKhz: -300000 })
    expect(out[2]).toEqual({ uv: 1100000, khz: 1410000, deltaKhz: -990000 })
  })

  it("S8: point 0 is the anchor and never moves", () => {
    expect(dragPoint(curve, 0, 30000, limits)).toEqual(curve)
  })
})
