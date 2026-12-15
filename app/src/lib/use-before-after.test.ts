import type { SetStateAction } from "react"
import { describe, expect, it } from "vitest"
import type { Measure } from "./before-after"
import { runBeforeAfter, type BAState } from "./use-before-after"

describe("before / after run", () => {
  it("I1: a failed change ends in a shown result that carries the reason", async () => {
    const m: Measure = { latencyUs: 500, cpuScore: 1000, gpuGflops: 200, memUsedGb: 12, procs: 300, cpuPct: 10 }
    let state = {} as BAState
    const set = (v: SetStateAction<BAState>) => void (state = typeof v === "function" ? v(state) : v)
    const r = await runBeforeAfter(async () => ({ m, sample: false }), async () => ({ ok: false, text: "You said no to the Windows prompt, so nothing changed." }), set, 0)
    expect(r.ok).toBe(false)
    expect(state).toMatchObject({ phase: "done", before: m, after: null, note: "You said no to the Windows prompt, so nothing changed." })
  })
})
