import { describe, expect, it, vi } from "vitest"

const tauri = { on: true, handler: null as null | ((e: { payload: unknown }) => void) }
vi.mock("@tauri-apps/api/core", () => ({ isTauri: () => tauri.on, invoke: async () => null }))
vi.mock("@tauri-apps/api/event", () => ({
  listen: async (_name: string, h: (e: { payload: unknown }) => void) => ((tauri.handler = h), () => (tauri.handler = null)),
}))

const { goTo, isFocused, listenNav, navNow, readNav } = await import("./nav")
const TABS = ["dashboard", "diagnose", "safety", "taskmgr"]

describe("nav focus", () => {
  it("U3: a nav event with a focus opens that tab and highlights the item", async () => {
    goTo("dashboard")
    const stop = await listenNav(TABS)
    tauri.handler!({ payload: { tab: "diagnose", focus: "stutter:abc" } })
    expect(navNow().tab).toBe("diagnose")
    expect(isFocused("stutter:abc")).toBe(true)
    expect(isFocused("boot")).toBe(false)
    stop()
  })

  it("U3: an unknown tab in a nav event changes nothing", async () => {
    goTo("safety", "e1")
    const stop = await listenNav(TABS)
    tauri.handler!({ payload: { tab: "nowhere", focus: "x" } })
    expect(navNow()).toMatchObject({ tab: "safety", focus: "e1" })
    stop()
  })

  it("U3: the same focus again counts as a new highlight", () => {
    goTo("diagnose", "boot")
    const first = navNow().seq
    goTo("diagnose", "boot")
    expect(navNow().seq).toBeGreaterThan(first)
  })

  it("U3: ?tab= and ?focus= open the tab and item on load; unknown tabs fall back", () => {
    expect(readNav("?tab=safety&focus=entry-7", TABS, "dashboard")).toEqual({ tab: "safety", focus: "entry-7" })
    expect(readNav("?tab=taskmgr", TABS, "dashboard")).toEqual({ tab: "taskmgr", focus: null })
    expect(readNav("?tab=bogus&focus=x", TABS, "dashboard")).toEqual({ tab: "dashboard", focus: null })
  })

  it("U3: a plain browser has no nav events to listen to", async () => {
    tauri.on = false
    tauri.handler = null
    const stop = await listenNav(TABS)
    expect(tauri.handler).toBeNull()
    stop()
    tauri.on = true
  })
})
