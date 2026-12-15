import { describe, expect, it } from "vitest"
import { allows, ordered, raiseMessage } from "./levels"

describe("level rules", () => {
  it("a tool runs at or below its area's level", () => {
    expect(allows("watch", "watch")).toBe(true)
    expect(allows("watch", "clean")).toBe(false)
    expect(allows("tune", "clean")).toBe(true)
    expect(allows("clean", "tune")).toBe(false)
  })

  it("the raise message matches the backend's", () => {
    expect(raiseMessage("memory", "clean")).toBe("Raise Memory to Clean to allow this")
    expect(raiseMessage("cpu", "tune")).toBe("Raise CPU to Tune to allow this")
  })

  it("areas come in a fixed order with Watch for any the service left out", () => {
    const rows = ordered([{ area: "storage", level: "clean" }, { area: "memory", level: "tune" }])
    expect(rows.map((r) => r.area)).toEqual(["memory", "storage", "cpu", "gpu", "tweaks", "services", "diagnose", "queue"])
    expect(rows.find((r) => r.area === "cpu")?.level).toBe("watch")
    expect(rows[0].level).toBe("tune")
  })
})
