import { describe, expect, it, vi } from "vitest"

const { invoke } = vi.hoisted(() => ({ invoke: vi.fn(async (..._args: unknown[]): Promise<unknown> => Promise.reject("`>1zb`: unknown unit `zb`")) }))
vi.mock("@tauri-apps/api/core", () => ({ isTauri: () => true, invoke }))
vi.mock("@tauri-apps/api/event", () => ({ listen: async () => () => {} }))

const { storageScan } = await import("./api")

describe("storageScan filter", () => {
  it("filter: sends the filter text with the scan and passes a rejected filter's reason back", async () => {
    const job = await storageScan("C:\\", () => {}, ">1zb")
    expect(invoke).toHaveBeenCalledWith("storage_scan", expect.objectContaining({ root: "C:\\", filter: ">1zb" }))
    expect(job.ok).toBe(false)
    if (!job.ok) expect(job.res).toEqual({ kind: "error", message: "`>1zb`: unknown unit `zb`" })
  })

  it("filter: sends no filter when the box holds only spaces", async () => {
    invoke.mockClear()
    await storageScan("C:\\", () => {}, "   ")
    expect((invoke.mock.calls[0][1] as { filter?: string }).filter).toBeUndefined()
  })
})
