import { describe, expect, it } from "vitest"
import { changedDeltas, exclusive, fanAction, gpuAction, readApply } from "./apply"

const pt = (uv: number, khz: number, deltaKhz: number) => ({ uv, khz, deltaKhz })

describe("gpu apply", () => {
  it("sends only the curve points that differ from the card's curve", () => {
    const stock = [pt(700000, 1500000, 0), pt(706250, 1515000, 15000), pt(712500, 1530000, 0)]
    const edited = [pt(700000, 1500000, 0), pt(706250, 1545000, 45000), pt(712500, 1500000, -30000)]
    expect(changedDeltas(stock, edited)).toEqual([[706250, 45000], [712500, -30000]])
    expect(changedDeltas(stock, stock)).toEqual([])
    // Point 0 is the anchor the service never writes, so it never counts as a change.
    expect(changedDeltas(stock, [pt(700000, 1530000, 30000), ...stock.slice(1)])).toEqual([])
  })

  it("set_gpu carries only the values the user changed", () => {
    expect(gpuAction({ powerLimitW: 200, coreOffsetMhz: null, memOffsetMhz: null })).toEqual({ kind: "set_gpu", powerLimitW: 200 })
    expect(gpuAction({ powerLimitW: null, coreOffsetMhz: 0, memOffsetMhz: 495 })).toEqual({ kind: "set_gpu", coreOffsetMhz: 0, memOffsetMhz: 495 })
    expect(gpuAction({ powerLimitW: null, coreOffsetMhz: null, memOffsetMhz: null })).toBeNull()
  })

  it("orders fan points by temperature, and Auto sends no points", () => {
    expect(fanAction([{ tempC: 80, speedPct: 90 }, { tempC: 40, speedPct: 30 }], false)).toEqual({
      kind: "set_fan",
      points: [{ tempC: 40, speedPct: 30 }, { tempC: 80, speedPct: 90 }],
    })
    expect(fanAction([{ tempC: 40, speedPct: 30 }], true)).toEqual({ kind: "set_fan", points: [] })
  })

  it("runs one elevated apply at a time, app-wide", async () => {
    let finish!: () => void
    const first = exclusive(() => new Promise<{ ok: boolean; text: string }>((r) => (finish = () => r({ ok: true, text: "done" }))))
    expect(await exclusive(async () => ({ ok: true, text: "second" }))).toEqual({ ok: false, text: "Another change is still being applied. Wait for it to finish." })
    finish()
    expect(await first).toEqual({ ok: true, text: "done" })
    expect(await exclusive(async () => ({ ok: true, text: "third" }))).toEqual({ ok: true, text: "third" })
  })

  it("reads the service's answer back in plain words", () => {
    const gpu = { power_limit_w: 200, core_offset_mhz: 105, mem_offset_mhz: 0, fan_auto: true, curve_deltas: 1 }
    expect(readApply({ ok: true, gpu })).toEqual({ ok: true, text: "Applied. Now 200 W · core +105 MHz · memory 0 MHz · fan automatic · 1 curve point changed" })
    expect(readApply({ ok: false, message: "cancelled" })).toEqual({ ok: false, text: "You said no to the Windows prompt, so nothing changed." })
    expect(readApply({ ok: false, message: "busy" })).toEqual({ ok: false, text: "Not applied: busy" })
  })
})
