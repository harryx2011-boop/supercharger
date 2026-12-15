import { describe, expect, it } from "vitest"
import { appRows, memoryParts } from "./memory-rules"

const GB = 1024 ** 3

describe("memory rules", () => {
  it("S1: the three parts keep Apps, Cache and Free in order with their GB and share of the total", () => {
    const parts = memoryParts({ appsGb: 16, cacheGb: 8, freeGb: 8, totalGb: 32 })
    expect(parts.map((p) => p.name)).toEqual(["Apps", "Cache", "Free"])
    expect(parts.map((p) => p.gb)).toEqual([16, 8, 8])
    expect(parts.map((p) => p.share)).toEqual([0.5, 0.25, 0.25])
    for (const p of parts) expect(p.text.length).toBeGreaterThan(10)
  })

  it("S1: a machine that reports no memory gives shares of 0, not NaN", () => {
    const parts = memoryParts({ appsGb: 0, cacheGb: 0, freeGb: 0, totalGb: 0 })
    expect(parts.map((p) => p.share)).toEqual([0, 0, 0])
  })

  it("S2: apps are listed biggest first, each with its share of the biggest", () => {
    const rows = appRows([
      { name: "Code", bytes: 1 * GB, cpu: null },
      { name: "Ollama", bytes: 4 * GB, cpu: null },
      { name: "Steam", bytes: 2 * GB, cpu: null },
    ])
    expect(rows.map((r) => r.name)).toEqual(["Ollama", "Steam", "Code"])
    expect(rows.map((r) => r.share)).toEqual([1, 0.5, 0.25])
  })

  it("S2: an empty list stays empty and a zero-byte list has no NaN share", () => {
    expect(appRows([])).toEqual([])
    expect(appRows([{ name: "Idle", bytes: 0, cpu: null }])[0].share).toBe(0)
  })

  it("S2: two apps with the same name stay two rows with their own keys", () => {
    const rows = appRows([
      { name: "chrome", bytes: 2 * GB, cpu: null },
      { name: "chrome", bytes: 1 * GB, cpu: null },
    ])
    expect(new Set(rows.map((r) => r.key)).size).toBe(2)
  })
})
