import { beforeEach, describe, expect, it, vi } from "vitest"

const tauri = { calls: [] as [string, Record<string, unknown>][], reply: { ok: true } as Record<string, unknown> }
vi.mock("@tauri-apps/api/core", () => ({ isTauri: () => true, invoke: async (n: string, a: Record<string, unknown>) => (tauri.calls.push([n, a]), tauri.reply) }))
vi.mock("@tauri-apps/api/event", () => ({ listen: async () => () => {} }))

const { idle, reduce, restartExplorer, sampleListing, sections, setSetting } = await import("./customize")

const listing = sampleListing()
const find = (id: string) => listing.settings.find((s) => s.id === id)!

// The view that drew these rows is rebuilt in places/optimize (Place.test.tsx); the rules stay here.
describe("customize", () => {
  beforeEach(() => void (tauri.calls = []))

  it("S19: a change to a restartExplorer setting is remembered until Explorer restarts", () => {
    const icons = find("desktop-icons")
    expect(icons.restartExplorer).toBe(true)
    expect(idle.pending).toEqual([])

    const changed = reduce(reduce(idle, { type: "ask", id: icons.id, state: "off" }), { type: "answer", setting: icons, reply: { ok: true, state: "off" } })
    expect(changed.pending).toEqual([icons.id])
    expect(changed.asked).toEqual({})
    expect(changed.errors).toEqual({})

    const restarted = reduce(changed, { type: "restarted" })
    expect(restarted.pending).toEqual([])
    expect(restarted.asked).toEqual({})
    expect(restarted.errors).toEqual({})
  })

  it("S19: a change that needs no restart, or one that failed, never raises the bar", () => {
    const quiet = find("clipboard-history")
    expect(reduce(idle, { type: "answer", setting: quiet, reply: { ok: true } }).pending).toEqual([])
    const icons = find("desktop-icons")
    expect(reduce(idle, { type: "answer", setting: icons, reply: { ok: false, message: "no" } }).pending).toEqual([])
  })

  it("S19: Restart Explorer asks the backend once and the bar counts changes, each setting once", () => {
    const [a, b] = [find("desktop-icons"), find("taskbar-widgets")]
    let ui = idle
    for (const s of [a, b, a]) ui = reduce(ui, { type: "answer", setting: s, reply: { ok: true } })
    expect(ui.pending).toEqual([a.id, b.id])
    return restartExplorer().then(() => expect(tauri.calls).toEqual([["explorer_restart", { args: {} }]]))
  })

  it("a change shows at once, and a failed one reverts and keeps the reason", () => {
    const s = find("item-checkboxes")
    const asked = reduce(idle, { type: "ask", id: s.id, state: "on" })
    expect(asked.asked[s.id]).toBe("on")
    expect(asked.errors[s.id]).toBeUndefined()

    const failed = reduce(asked, { type: "answer", setting: s, reply: { ok: false, message: "Windows did not keep the change" } })
    expect(failed.asked[s.id]).toBeUndefined()
    expect(failed.errors[s.id]).toBe("Windows did not keep the change")
    expect(failed.pending).toEqual([])
    expect(reduce(failed, { type: "ask", id: s.id, state: "on" }).errors[s.id]).toBeUndefined()
  })

  it("only admin settings carry needsAdmin, and a select lists its options with the current one", () => {
    expect(listing.settings.filter((s) => s.needsAdmin).map((s) => s.id)).toEqual(["developer-mode"])
    const combine = find("taskbar-combine")
    expect(combine.kind).toBe("select")
    expect(combine.state).toBe("always")
    expect(combine.options.map((o) => o.label)).toEqual(["Always", "When the taskbar is full", "Never"])
    expect(listing.settings.filter((s) => s.kind === "toggle").every((s) => s.options.map((o) => o.id).join() === "on,off")).toBe(true)
  })

  it("search narrows by label, hint or group and drops empty groups", () => {
    expect(sections(listing, "").map((s) => s.group)).toEqual(["Desktop", "Taskbar", "Explorer", "Gaming", "System"])
    expect(sections(listing, "taskbar").flatMap((s) => s.rows.map((r) => r.id))).toContain("taskbar-combine")
    expect(sections(listing, "clipboard").map((s) => s.group)).toEqual(["System"])
    expect(sections(listing, "zzz")).toEqual([])
    expect(sections(listing, "").flatMap((s) => s.rows)).toHaveLength(listing.settings.length)
  })

  it("changes go to setting_set with the id and the state", async () => {
    await setSetting("taskbar-combine", "never")
    expect(tauri.calls).toEqual([["setting_set", { id: "taskbar-combine", state: "never", args: { id: "taskbar-combine", state: "never" } }]])
  })
})
