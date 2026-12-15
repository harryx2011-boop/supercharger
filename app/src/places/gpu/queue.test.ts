import { describe, expect, it } from "vitest"
import { actionsFor, afterApplied, barText, emptyEdits, fanEdit, waiting, type Edits } from "./queue"

const edits = (e: Partial<Edits>): Edits => ({ ...emptyEdits, ...e })
const FAN = [
  { tempC: 40, speedPct: 30 },
  { tempC: 80, speedPct: 100 },
]

describe("GPU apply queue", () => {
  it("nothing touched: no waiting changes, no actions, and the bar says nothing", () => {
    expect(waiting(emptyEdits)).toEqual([])
    expect(actionsFor(emptyEdits)).toEqual([])
    expect(barText(0)).toBe("")
  })

  it("the bar counts changes in the words of the Optimize bar", () => {
    expect(barText(1)).toBe("1 change waiting.")
    expect(barText(3)).toBe("3 changes waiting.")
  })

  it("each touched part is one waiting change, named with its value", () => {
    const e = edits({ power: 190, core: 90, mem: -200, fan: { auto: false, points: FAN }, curve: [[800000, 15000]] })
    expect(waiting(e)).toEqual(["Power limit 190 W", "Core clock +90 MHz", "Memory clock -200 MHz", "Fan curve", "Voltage curve"])
  })

  it("automatic fan is named as such", () => {
    expect(waiting(edits({ fan: { auto: true, points: FAN } }))).toEqual(["Fan automatic"])
  })

  it("power and clocks go together in one set_gpu with only the touched values, then the fan, then the curve", () => {
    const e = edits({ power: 190, core: 90, fan: { auto: false, points: [FAN[1], FAN[0]] }, curve: [[800000, 15000]] })
    expect(actionsFor(e)).toEqual([
      { kind: "set_gpu", powerLimitW: 190, coreOffsetMhz: 90 },
      { kind: "set_fan", points: FAN },
      { kind: "set_curve", deltas: [[800000, 15000]] },
    ])
  })

  it("automatic fan sends no points", () => {
    expect(actionsFor(edits({ fan: { auto: true, points: FAN } }))).toEqual([{ kind: "set_fan", points: [] }])
  })

  it("a zero offset is still a change when it was touched", () => {
    expect(actionsFor(edits({ core: 0 }))).toEqual([{ kind: "set_gpu", coreOffsetMhz: 0 }])
  })

  it("after an action succeeds only the parts it covered are cleared; the rest still wait", () => {
    const e = edits({ power: 190, core: 90, fan: { auto: true, points: FAN }, curve: [[800000, 15000]] })
    const afterGpu = afterApplied(e, { kind: "set_gpu", powerLimitW: 190, coreOffsetMhz: 90 })
    expect(afterGpu).toEqual(edits({ fan: { auto: true, points: FAN }, curve: [[800000, 15000]] }))
    expect(waiting(afterApplied(afterGpu, { kind: "set_fan", points: [] }))).toEqual(["Voltage curve"])
    expect(afterApplied(afterApplied(afterGpu, { kind: "set_fan", points: [] }), { kind: "set_curve", deltas: [] })).toEqual(emptyEdits)
  })

  it("a reset to stock clears everything", () => {
    expect(afterApplied(edits({ power: 190, curve: [[1, 2]] }), { kind: "reset" })).toEqual(emptyEdits)
  })

  it("switching the fan back to the card's own automatic mode is no change", () => {
    expect(fanEdit(true, FAN, true)).toBeNull()
    expect(fanEdit(true, FAN, false)).toEqual({ auto: true, points: FAN })
    expect(fanEdit(false, FAN, true)).toEqual({ auto: false, points: FAN })
  })
})
