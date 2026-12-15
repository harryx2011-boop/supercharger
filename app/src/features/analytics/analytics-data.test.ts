import { describe, expect, it } from "vitest"
import type { Bucket } from "@/lib/history"
import { coreBars, coreGrid, dayHours, topApps, weekGrid } from "./analytics-data"

const H = 3600
const empty = { cache_mb: null, cpu_pct: null, gpu_pct: null, gpu_temp_c: null, gpu_w: null, disk_mbps: null, net_mbps: null }

// 168 hourly buckets ending at the current hour; RAM value = bucket index, bucket 100 has no data.
function week(now: Date): Bucket[] {
  const hourStart = Math.floor(new Date(now).setMinutes(0, 0, 0) / 1000)
  return Array.from({ length: 168 }, (_, i) => ({ ...empty, t: hourStart - (167 - i) * H, ram_used_pct: i === 100 ? null : i }))
}

describe("analytics data", () => {
  it("F10: lays Week buckets out as 7 days x 24 hours, shaded by rank, with null cells empty", () => {
    const now = new Date(2026, 6, 15, 15, 30) // no DST change in the week before
    const g = weekGrid(week(now), "ram_used_pct", now)
    expect(g.length).toBe(7)
    for (const row of g) expect(row.cells.length).toBe(24)

    const today = g[6].cells
    expect(today[15].value).toBe(167)
    expect(today[15].shade).toBe(1)
    expect(today[16].value).toBeNull()
    expect(today[16].shade).toBeNull()

    // Six days back at midnight is bucket 8, the smallest value still on the grid.
    expect(g[0].cells[0].value).toBe(8)
    expect(g[0].cells[0].shade).toBe(0)
    const mid = g.flatMap((r) => r.cells).find((c) => c.value === 88)!
    expect(mid.shade).toBeCloseTo((88 - 8) / (167 - 8))

    const gap = g.flatMap((r) => r.cells).filter((c) => c.value === null && c.t <= today[15].t)
    expect(gap.length).toBe(1)
    expect(gap[0].shade).toBeNull()
  })

  it("F11: top apps are sorted by memory and capped at 10, per-core bars match cpuCores", () => {
    const procs = Array.from({ length: 12 }, (_, i) => ({ name: `app${i}`, bytes: ((i * 7) % 12) * 1e8, cpu: i }))
    const top = topApps(procs)
    expect(top.length).toBe(10)
    expect(top.map((p) => p.gb)).toEqual([...top.map((p) => p.gb)].sort((a, b) => b - a))
    expect(top[0].name).toBe("app5")

    const cores = [12, 80, 33.3, 0]
    expect(coreBars(cores)).toEqual([
      { core: "0", pct: 12 },
      { core: "1", pct: 80 },
      { core: "2", pct: 33.3 },
      { core: "3", pct: 0 },
    ])
  })

  it("averages Day buckets into 24 hourly bars and keeps empty hours empty", () => {
    const start = Math.floor(new Date(2026, 10, 6, 16).getTime() / 1000)
    const day: Bucket[] = Array.from({ length: 288 }, (_, i) => ({
      ...empty,
      t: start + i * 300,
      ram_used_pct: null,
      cpu_pct: i < 12 ? null : i % 2 ? 40 : 20,
    }))
    const bars = dayHours(day, "cpu_pct")
    expect(bars.length).toBe(24)
    expect(bars[0].value).toBeNull()
    expect(bars[1].value).toBe(30)
    expect(bars[1].hour).toBe("17:00")
  })

  it("groups Day buckets by clock hour even when they do not start on the hour", () => {
    const start = Math.floor(new Date(2026, 6, 14, 16, 30).getTime() / 1000)
    const day: Bucket[] = Array.from({ length: 288 }, (_, i) => ({ ...empty, t: start + i * 300, ram_used_pct: null, cpu_pct: i < 6 ? 10 : 50 }))
    const bars = dayHours(day, "cpu_pct")
    expect(bars.length).toBe(24)
    // 16:30-16:55 today is the oldest hour and falls off; the last bar is the current, partial 16:00.
    expect(bars[0].hour).toBe("17:00")
    expect(bars[0].value).toBe(50)
    expect(bars[23].hour).toBe("16:00")
  })

  it("turns the last minute of per-core samples into one row per core", () => {
    const g = coreGrid([[10, 90], [20, 100], [30, 50]])
    expect(g.map((r) => r.cells.map((c) => c.value))).toEqual([[10, 20, 30], [90, 100, 50]])
    expect(g[1].cells[1].shade).toBe(1)
    expect(g[0].label).toBe("Core 0")
  })
})
