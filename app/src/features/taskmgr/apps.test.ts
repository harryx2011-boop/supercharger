import { describe, expect, it } from "vitest"
import { filterApps, removeAsk, safeIds, said, sampleApps } from "./apps"

describe("Store app remover", () => {
  const apps = sampleApps()

  it("S25: search matches the name, the package name or the publisher; the tag filter narrows", () => {
    expect(filterApps(apps, "xbox", null).map((a) => a.display)).toEqual(["Xbox"])
    expect(filterApps(apps, "spotify ab", null).map((a) => a.display)).toEqual(["Spotify"])
    expect(filterApps(apps, "", "safe").map((a) => a.display)).toEqual(["Microsoft News", "Tips", "Clipchamp"])
    expect(filterApps(apps, "tips", "caution")).toEqual([])
  })

  it("S25: 'tick safe apps' picks only the Safe ones", () => {
    expect(safeIds(apps)).toHaveLength(3)
  })

  it("S25: removing a Leave-on app names it and asks with the destructive button", () => {
    const store = apps.filter((a) => a.tag === "leave_on")
    const ask = removeAsk([apps[0], ...store])
    expect(ask.title).toBe("Remove 2 apps?")
    expect(ask.body).toContain("keep Microsoft Store")
    expect(ask.destructive).toBe(true)
    expect(removeAsk([apps[0]]).destructive).toBe(false)
    expect(removeAsk([apps[0]]).confirm).toBe("Remove it")
  })

  it("S25: the result line counts what worked and keeps each distinct failure once", () => {
    const r = { kind: "live", data: { ok: false, done: ["a", "b"], failed: [{ id: "c", message: "In use." }, { id: "d", message: "In use." }] } } as const
    expect(said(r as never, "Removed")).toBe("Removed 2 apps. In use.")
    expect(said({ kind: "live", data: { ok: true, done: [], failed: [] } } as never, "Put back")).toBe("Nothing changed.")
  })
})
