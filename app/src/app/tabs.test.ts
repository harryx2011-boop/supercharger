import { describe, expect, it } from "vitest"
import { DEFAULT_TAB, TABS, splitBar } from "./tabs"

describe("phone tab bar (v0.5 B4)", () => {
  it("puts the four bar tabs on the bar in registry order and the rest under More", () => {
    const { bar, more } = splitBar(TABS, "dashboard")
    expect(bar.map((t) => t.value)).toEqual(["dashboard", "memory", "gpu", "tweaks"])
    expect(more.map((t) => t.value)).not.toContain("dashboard")
    expect(bar.length + more.length).toBe(TABS.length)
  })

  it("lights More only when the open tab lives under More", () => {
    expect(splitBar(TABS, "tweaks").moreActive).toBe(false)
    expect(splitBar(TABS, "storage").moreActive).toBe(true)
  })
})

describe("tab registry", () => {
  it("S1: lists the tabs in order with dashboard default", () => {
    expect(TABS.map((t) => t.value)).toEqual([
      "dashboard",
      "analytics",
      "memory",
      "taskmgr",
      "gpu",
      "cuda",
      "tweaks",
      "customize",
      "storage",
      "diagnose",
      "checkup",
      "safety",
      "ai",
    ])
    for (const t of TABS) {
      expect(t.label).toBeTruthy()
      expect(t.icon).toBeTruthy()
      expect(t.screen).toBeTruthy()
    }
    expect(DEFAULT_TAB).toBe("dashboard")
  })
})
