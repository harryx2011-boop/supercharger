import { describe, expect, it } from "vitest"
import { spillAlert } from "./spill"

const GB = 1024 ** 3
const s = (dedicatedGb: number, sharedGb: number) => ({ dedicated: dedicatedGb * GB, shared: sharedGb * GB })

describe("VRAM spill alert", () => {
  it("S1: fires when shared memory climbs while dedicated is nearly full", () => {
    expect(spillAlert([s(7.6, 0.2), s(7.7, 0.6), s(7.7, 1.1)], 8 * GB)).toBe(true)
  })

  it("S2: stays quiet when dedicated has room, or shared is flat", () => {
    expect(spillAlert([s(4, 0.2), s(4, 0.6), s(4, 1.1)], 8 * GB)).toBe(false)
    expect(spillAlert([s(7.7, 1), s(7.7, 1), s(7.7, 1)], 8 * GB)).toBe(false)
    expect(spillAlert([s(7.7, 1)], 8 * GB)).toBe(false)
  })
})
