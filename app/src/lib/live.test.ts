import { describe, expect, it } from "vitest"
import { fetchSnapshot, freedLabel, normalize, readReply, split } from "./live"

const GB = 1024 ** 3

describe("live snapshot", () => {
  it("S6: apps is total minus free minus cache, never negative", () => {
    expect(split({ totalBytes: 32 * GB, freeBytes: 8 * GB, cacheBytes: 10 * GB })).toEqual({ appsGb: 14, cacheGb: 10, freeGb: 8, totalGb: 32 })
    const odd = split({ totalBytes: 8 * GB, freeBytes: 6 * GB, cacheBytes: 4 * GB })
    expect(odd.appsGb).toBe(0)
  })

  it("S7: outside tauri the snapshot is sample data", async () => {
    const s = await fetchSnapshot()
    expect(s.source).toBe("sample")
    expect(s.totalBytes).toBeGreaterThan(0)
    expect(s.cpuCores.length).toBeGreaterThan(0)
    expect(s.disks.length).toBeGreaterThan(0)
  })

  it("fills the newer lists when an older backend leaves them out", () => {
    const s = normalize({ totalBytes: 8 * GB, freeBytes: GB, cacheBytes: GB, cpu: 5, gpu: null, procs: [{ name: "a", bytes: 1 }] })
    expect(s.cpuCores).toEqual([])
    expect(s.disks).toEqual([])
    expect(s.procs[0].cpu).toBeNull()
    expect(s.uptimeS).toBeNull()
  })

  it("reads unknown GPU clocks, fan and limit as null, never 0", () => {
    const gpu = { name: "g", util: 1, tempC: 50, watts: 90, vramUsed: 1, vramTotal: 2, limitMinW: 125, limitMaxW: 240, limitDefaultW: 215, fans: 1 }
    const s = normalize({ totalBytes: 8 * GB, freeBytes: GB, cacheBytes: GB, cpu: 5, gpu, procs: [] })
    expect(s.gpu).toMatchObject({ coreMhz: null, memMhz: null, fanPct: null, limitW: null, fanAuto: null })
    const live = normalize({ totalBytes: 8 * GB, freeBytes: GB, cacheBytes: GB, cpu: 5, gpu: { ...gpu, limitW: 200, fanAuto: false, coreMhz: null }, procs: [] })
    expect(live.gpu).toMatchObject({ limitW: 200, fanAuto: false, coreMhz: null })
  })
})

describe("service replies", () => {
  it("S12: service replies become a freed amount or a plain message", () => {
    expect(readReply({ reply: "optimized", report: { freed_mb: 2575 } })).toEqual({ ok: true, freedMb: 2575 })
    expect(readReply({ reply: "cooldown", retry_after_s: 42 })).toEqual({ ok: false, message: "Cooling down, try again in 42 s" })
    expect(readReply({ reply: "error", code: "not_allowed" })).toEqual({ ok: false, message: "The service refused: not_allowed" })
  })
})

describe("freed label", () => {
  it("S12: shows GB, MB, or nothing-to-free for the freed amount", () => {
    expect(freedLabel(2575)).toBe("Freed 2.5 GB")
    expect(freedLabel(300)).toBe("Freed 300 MB")
    expect(freedLabel(0)).toBe("Nothing to free right now")
    expect(freedLabel(-400)).toBe("Nothing to free right now")
  })
})
