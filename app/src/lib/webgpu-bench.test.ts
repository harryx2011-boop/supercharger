import { afterEach, describe, expect, it, vi } from "vitest"
import { webgpuMatmul } from "./webgpu-bench"

afterEach(() => vi.unstubAllGlobals())

describe("WebGPU benchmark", () => {
  it("S2: a device that cannot be created is a plain failure, not a thrown error (audit supercharger-quality-3)", async () => {
    const adapter = { requestDevice: async () => { throw new Error("device lost") } }
    vi.stubGlobal("navigator", { gpu: { requestAdapter: async () => adapter } })
    expect(await webgpuMatmul()).toEqual({ ok: false, message: "Error: device lost" })
  })
  it("S3: an adapter request that rejects is a plain failure too", async () => {
    vi.stubGlobal("navigator", { gpu: { requestAdapter: async () => { throw new Error("driver") } } })
    expect(await webgpuMatmul()).toEqual({ ok: false, message: "Error: driver" })
  })
  it("S1: says plainly when the window has no WebGPU instead of inventing a score", async () => {
    expect(await webgpuMatmul()).toEqual({ ok: false, message: "WebGPU is not available in this window." })
  })
})
