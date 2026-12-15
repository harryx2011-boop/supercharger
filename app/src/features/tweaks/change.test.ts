import { describe, expect, it } from "vitest"
import type { OdSync } from "@/lib/use-od-sync"
import { changeLine, setByOd } from "./change"
import type { Tweak } from "./queue"

const base: Tweak = {
  id: "menu-delay", name: "Faster menus", category: "Windows", what: "Menus open sooner.", evidence: "proven", source: "",
  costs: [], expert: false, needsAdmin: false, needsReboot: false, state: "off", odKey: "ReduceMenuDelay",
  steps: [
    { kind: "registry", target: "HKCU\\Control Panel\\Desktop", name: "MenuShowDelay", from: "400", to: "200" },
    { kind: "registry", target: "HKCU\\Control Panel\\Mouse", name: "MouseHoverTime", from: "400", to: "100" },
  ],
}

const od = (verdict: OdSync["byKey"][string]["verdict"]): OdSync => ({
  enabled: true, loading: false, error: null, unknownKeys: [],
  byKey: { ReduceMenuDelay: { verdict, state: "applied", at: "2026-11-18T10:00:00Z", appVersion: "2.29.0", differing: [] } },
})

describe("card change line (v0.5 B5)", () => {
  it("shows the first step's value as from -> to and counts the rest", () => {
    expect(changeLine(base)).toEqual({ name: "MenuShowDelay", from: "400", to: "200", more: 1 })
  })

  it("has no line when the tweak has no steps", () => {
    expect(changeLine({ ...base, steps: [] })).toBeNull()
    expect(changeLine({ ...base, steps: undefined })).toBeNull()
  })
})

describe("set by optimizerDuck marker (v0.5 B5)", () => {
  it("shows only when the sync verdict is set-by-od", () => {
    expect(setByOd(base, od("set-by-od"))).toBe(true)
    for (const v of ["changed-since", "reverted", "failed", "unverified"] as const) expect(setByOd(base, od(v))).toBe(false)
  })

  it("never shows without an odKey or while sync is off", () => {
    expect(setByOd({ ...base, odKey: null }, od("set-by-od"))).toBe(false)
    expect(setByOd(base, { ...od("set-by-od"), enabled: false })).toBe(false)
  })
})
