/// <reference types="node" />
import { existsSync } from "node:fs"
import { fileURLToPath } from "node:url"
import { describe, expect, it } from "vitest"
import { DEFAULT_PLACE, LEGACY_TABS, PLACES } from "./registry"

const OLD_IDS = [
  "dashboard", "analytics", "memory", "taskmgr", "gpu", "cuda", "tweaks",
  "customize", "storage", "diagnose", "checkup", "safety", "ai",
]

describe("places registry", () => {
  it("S1: lists the nine places in order, each with a label, an icon and a loader", () => {
    expect(PLACES.map((p) => p.label)).toEqual([
      "Dashboard", "Optimize", "Memory", "Storage", "Apps", "GPU", "Diagnose", "Safety", "AI",
    ])
    for (const p of PLACES) {
      expect(p.id).toMatch(/^[a-z]+$/)
      expect(p.icon).toBeTruthy()
      expect(typeof p.load).toBe("function")
    }
  })

  it("critic 13: Optimize and Storage have no sentence under the title; the others have one", () => {
    expect(PLACES.filter((p) => !p.blurb).map((p) => p.id)).toEqual(["optimize", "storage"])
    for (const p of PLACES) if (p.blurb) expect(p.blurb).toMatch(/^[A-Z].{10,}\.$/)
  })

  it("S1: Dashboard is the default and ids are unique", () => {
    expect(DEFAULT_PLACE).toBe("dashboard")
    expect(PLACES[0].id).toBe(DEFAULT_PLACE)
    expect(new Set(PLACES.map((p) => p.id)).size).toBe(PLACES.length)
  })

  it("S1: groups run 1, 2, 3 in rail order (Dashboard to Storage, Apps to Diagnose, Safety and AI)", () => {
    expect(PLACES.map((p) => p.group)).toEqual([1, 1, 1, 1, 2, 2, 2, 3, 3])
  })

  it("S1: every place has its Place module on disk", () => {
    for (const p of PLACES) {
      const file = fileURLToPath(new URL(`./${p.id}/Place.tsx`, import.meta.url))
      expect(existsSync(file), p.id).toBe(true)
    }
  })

  it("S4: every one of the 13 old tab ids maps to one of the nine places", () => {
    expect(Object.keys(LEGACY_TABS).sort()).toEqual([...OLD_IDS].sort())
    const ids = new Set(PLACES.map((p) => p.id))
    for (const old of OLD_IDS) expect(ids.has(LEGACY_TABS[old].place), old).toBe(true)
  })
})
