import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"

const GB = 1024 ** 3
const sum = (cats: { bytes: number }[] = []) => cats.reduce((a, c) => a + c.bytes, 0)

describe("scanStore in a browser (sample frames)", () => {
  beforeEach(() => vi.useFakeTimers())
  afterEach(() => vi.useRealTimers())

  it("S18: Rescan walks from nothing to the full drive, categories growing as data arrives", async () => {
    const { scanStore } = await import("./scanStore")
    expect(scanStore.get("C:").phase).toBe("idle")
    const started = scanStore.start("C:")
    await vi.advanceTimersByTimeAsync(350)
    const first = scanStore.get("C:")
    expect(first.phase).toBe("scanning")
    const early = sum(first.progress?.partial?.categories)
    await vi.advanceTimersByTimeAsync(350 * 3)
    expect(sum(scanStore.get("C:").progress?.partial?.categories)).toBeGreaterThan(early)
    await vi.advanceTimersByTimeAsync(350 * 12)
    await started
    const done = scanStore.get("C:")
    expect(done.phase).toBe("done")
    expect(sum(done.result?.categories)).toBeCloseTo(588 * GB, -6)
    expect(done.result?.tree.children.length).toBeGreaterThan(0)
  })

  it("S18: a second start while scanning does not start a second walk", async () => {
    const { scanStore } = await import("./scanStore")
    void scanStore.start("D:")
    await vi.advanceTimersByTimeAsync(350)
    const before = scanStore.get("D:")
    await scanStore.start("D:")
    expect(scanStore.get("D:")).toBe(before)
    await vi.advanceTimersByTimeAsync(350 * 14)
  })

  it("S18: cancel stops the scan and says so; the stream is silent afterwards", async () => {
    const { scanStore } = await import("./scanStore")
    void scanStore.start("E:")
    await vi.advanceTimersByTimeAsync(350 * 2)
    await scanStore.cancel("E:")
    const stopped = scanStore.get("E:")
    expect(stopped.phase).toBe("cancelled")
    expect(stopped.message).toBe("Scan cancelled.")
    await vi.advanceTimersByTimeAsync(350 * 14)
    expect(scanStore.get("E:")).toBe(stopped)
  })
})

describe("scanStore in the app window", () => {
  it("S18: a scan the backend refuses ends in error with its reason", async () => {
    vi.resetModules()
    vi.doMock("@tauri-apps/api/core", () => ({ isTauri: () => true, invoke: async () => Promise.reject("Access is denied.") }))
    vi.doMock("@tauri-apps/api/event", () => ({ listen: async () => () => {} }))
    const { scanStore } = await import("./scanStore")
    await scanStore.start("C:")
    expect(scanStore.get("C:")).toMatchObject({ phase: "error", message: "Access is denied." })
    vi.doUnmock("@tauri-apps/api/core")
    vi.doUnmock("@tauri-apps/api/event")
  })
})
