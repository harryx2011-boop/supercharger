import { describe, expect, it, vi } from "vitest"
import { currentGpuJob, endGpuJob, stopGpuJob, trackGpuJob } from "./gpu-job"

describe("running GPU job", () => {
  it("I7: a started job stays known after its panel goes, and Stop ends it", async () => {
    const unlisten = vi.fn()
    trackGpuJob({ id: "j1", kind: "tune", unlisten })
    expect(currentGpuJob()).toMatchObject({ id: "j1", kind: "tune" })
    expect(await stopGpuJob()).toBe(true)
    expect(unlisten).toHaveBeenCalled()
    expect(currentGpuJob()).toBeNull()
  })

  it("I7: the done event of that job clears it; another job's does not", () => {
    trackGpuJob({ id: "j2", kind: "stress", unlisten: () => {} })
    endGpuJob("other")
    expect(currentGpuJob()?.id).toBe("j2")
    endGpuJob("j2")
    expect(currentGpuJob()).toBeNull()
  })
})
