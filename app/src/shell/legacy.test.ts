import { describe, expect, it, vi } from "vitest"

const tauri = { handler: null as null | ((e: { payload: unknown }) => void) }
vi.mock("@tauri-apps/api/core", () => ({ isTauri: () => true, invoke: async () => null }))
vi.mock("@tauri-apps/api/event", () => ({
  listen: async (_name: string, h: (e: { payload: unknown }) => void) => ((tauri.handler = h), () => (tauri.handler = null)),
}))

const { goTo, listenNav, navNow, readNav } = await import("@/lib/nav")
const { NAV_IDS, resolvePlace } = await import("@/places/registry")

describe("old tab ids", () => {
  it("S3: goTo('taskmgr') opens Apps", () => {
    goTo("taskmgr")
    expect(resolvePlace(navNow().tab).place.id).toBe("apps")
  })

  it("S3: ?tab=tweaks opens Optimize", () => {
    const { tab } = readNav("?tab=tweaks", NAV_IDS, "dashboard")
    expect(resolvePlace(tab).place.id).toBe("optimize")
  })

  it("S3: a nav event with 'checkup' opens Diagnose on the Weekly checkup section", async () => {
    goTo("dashboard")
    const stop = await listenNav(NAV_IDS)
    tauri.handler!({ payload: { tab: "checkup" } })
    const open = resolvePlace(navNow().tab)
    expect(open.place.id).toBe("diagnose")
    expect(open.section).toBe("checkup")
    stop()
  })

  it("S3: an id that is already a place opens that place with no section", () => {
    expect(resolvePlace("storage").place.id).toBe("storage")
    expect(resolvePlace("storage").section).toBeUndefined()
    expect(resolvePlace("optimize").place.id).toBe("optimize")
  })

  it("S3: an unknown id opens Dashboard", () => {
    expect(resolvePlace("nowhere").place.id).toBe("dashboard")
    expect(resolvePlace("").place.id).toBe("dashboard")
    expect(readNav("?tab=bogus", NAV_IDS, "dashboard")).toEqual({ tab: "dashboard", focus: null })
  })
})
