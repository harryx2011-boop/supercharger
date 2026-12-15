import { describe, expect, it } from "vitest"
import { angleToValue, keyStep, valueToAngle } from "./dial-math"

const range = { min: 0, max: 100, step: 5, sweep: 270 }

describe("dial math", () => {
  it("S2: maps 0, 50, 100 to -135, 0, 135 degrees", () => {
    expect(valueToAngle(0, range)).toBe(-135)
    expect(valueToAngle(50, range)).toBe(0)
    expect(valueToAngle(100, range)).toBe(135)
  })

  it("S3: clamps past the arc and snaps to the step", () => {
    expect(angleToValue(170, range)).toBe(100)
    expect(angleToValue(-170, range)).toBe(0)
    expect(angleToValue(4, range)).toBe(50) // 51.5 -> 50
    expect(angleToValue(8, range)).toBe(55) // 53.0 -> 55
  })

  it("S5: arrow keys step and stop at the ends", () => {
    expect(keyStep(100, "ArrowUp", range)).toBe(100)
    expect(keyStep(100, "ArrowDown", range)).toBe(95)
    expect(keyStep(0, "ArrowLeft", range)).toBe(0)
    expect(keyStep(50, "ArrowRight", range)).toBe(55)
    expect(keyStep(50, "Enter", range)).toBe(50)
  })
})
