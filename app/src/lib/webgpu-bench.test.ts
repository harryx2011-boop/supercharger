import { describe, expect, it } from "vitest"
import { webgpuMatmul } from "./webgpu-bench"

describe("WebGPU benchmark", () => {
  it("S1: says plainly when the window has no WebGPU instead of inventing a score", async () => {
    expect(await webgpuMatmul()).toEqual({ ok: false, message: "WebGPU is not available in this window." })
  })
})
