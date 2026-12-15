import { beforeEach, describe, expect, it, vi } from "vitest"

const tauri = { calls: [] as [string, Record<string, unknown>][] }
vi.mock("@tauri-apps/api/core", () => ({ isTauri: () => true, invoke: async (n: string, a: Record<string, unknown>) => (tauri.calls.push([n, a]), { ok: true }) }))
vi.mock("@tauri-apps/api/event", () => ({ listen: async () => () => {} }))

const { changeWord, driverLine, fixTab, nvidiaUrl, reportFocus, skipDriver } = await import("./checkup")

const driver = { installed: "566.14", pageUrl: "https://www.nvidia.com/en-us/drivers/", checkedT: 0 }

describe("checkup", () => {
  beforeEach(() => void (tauri.calls = []))

  it("Checkup: each fix opens the tab that fixes it", () => {
    expect(fixTab({ kind: "tab", target: "diagnose" })).toBe("diagnose")
    expect(fixTab({ kind: "clean" })).toBe("storage")
    expect(fixTab({ kind: "tweaks" })).toBe("tweaks")
    expect(fixTab({ kind: "startup" })).toBe("taskmgr")
    expect(fixTab({ kind: "optimize" })).toBeNull()
  })

  it("Checkup: each change reads against last week", () => {
    expect(changeWord("worse")).toBe("Worse than last week")
    expect(changeWord("new")).toBe("New this week")
  })

  it("Checkup: a report:<id> focus picks that report", () => {
    expect(reportFocus("report:r7")).toBe("r7")
    expect(reportFocus("driver")).toBeNull()
  })

  it("Checkup: the driver card says installed versus latest in words", () => {
    expect(driverLine({ ...driver, status: "current" })).toBe("You have the latest driver, 566.14.")
    expect(driverLine({ ...driver, status: "update", latest: "566.36" })).toBe("566.36 is out. You have 566.14.")
    expect(driverLine({ ...driver, status: "skipped", latest: "566.36" })).toBe("You skipped 566.36. You have 566.14.")
    expect(driverLine({ ...driver, status: "unknown", message: "NVIDIA did not answer." })).toBe("NVIDIA did not answer.")
  })

  it("Checkup: skip this version calls driver_skip with that version", async () => {
    await skipDriver("566.36")
    expect(tauri.calls).toEqual([["driver_skip", { version: "566.36", args: { version: "566.36" } }]])
  })

  it("Checkup: only NVIDIA https links open", () => {
    expect(nvidiaUrl("https://www.nvidia.com/download/driverResults.aspx/1")).toBe(true)
    expect(nvidiaUrl("https://us.download.nvidia.com/notes.pdf")).toBe(true)
    expect(nvidiaUrl("http://www.nvidia.com/")).toBe(false)
    expect(nvidiaUrl("https://nvidia.com.evil.example/")).toBe(false)
    expect(nvidiaUrl("file:///C:/Windows")).toBe(false)
    expect(nvidiaUrl(undefined)).toBe(false)
  })
})
