import { describe, expect, it } from "vitest"
import { deltas, type Measure } from "./before-after"

describe("before / after", () => {
  const before: Measure = { latencyUs: 500, cpuScore: 1000, gpuGflops: 200, memUsedGb: 12, procs: 300, cpuPct: 10 }

  it("S1: reports each change with its direction: lower latency is better, higher score is better", () => {
    const after: Measure = { latencyUs: 400, cpuScore: 1100, gpuGflops: 200, memUsedGb: 13, procs: 290, cpuPct: 10 }
    const rows = Object.fromEntries(deltas(before, after).map((r) => [r.key, r]))
    expect(rows.latencyUs).toMatchObject({ pct: -20, verdict: "better" })
    expect(rows.cpuScore).toMatchObject({ pct: 10, verdict: "better" })
    expect(rows.gpuGflops).toMatchObject({ pct: 0, verdict: "same" })
    expect(rows.memUsedGb.verdict).toBe("worse")
    expect(rows.procs.verdict).toBe("better")
  })

  it("S2: treats changes under 2% as noise and skips values either side lacks", () => {
    const after: Measure = { ...before, cpuScore: 1015, gpuGflops: null }
    const rows = deltas(before, after)
    expect(rows.find((r) => r.key === "cpuScore")?.verdict).toBe("same")
    expect(rows.find((r) => r.key === "gpuGflops")).toBeUndefined()
  })
})
