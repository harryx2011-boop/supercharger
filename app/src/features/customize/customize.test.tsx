import { beforeEach, describe, expect, it, vi } from "vitest"
import { renderToStaticMarkup } from "react-dom/server"

const tauri = { calls: [] as [string, Record<string, unknown>][], reply: { ok: true } as Record<string, unknown> }
vi.mock("@tauri-apps/api/core", () => ({ isTauri: () => true, invoke: async (n: string, a: Record<string, unknown>) => (tauri.calls.push([n, a]), tauri.reply) }))
vi.mock("@tauri-apps/api/event", () => ({ listen: async () => () => {} }))

const { idle, reduce, restartExplorer, sampleListing, sections, setSetting } = await import("./customize")
const { CustomizeView } = await import("./CustomizeView")
const { TooltipProvider } = await import("@/components/ui/tooltip")

const listing = sampleListing()
const find = (id: string) => listing.settings.find((s) => s.id === id)!
const noop = () => {}

function view(ui = idle, q = "") {
  return renderToStaticMarkup(
    <TooltipProvider>
      <CustomizeView listing={listing} ui={ui} q={q} onQ={noop} onChange={noop} restart={{ busy: false, onRestart: noop }} />
    </TooltipProvider>,
  )
}

describe("customize", () => {
  beforeEach(() => void (tauri.calls = []))

  it("S19: a change to a restartExplorer setting shows the Restart Explorer bar until Explorer restarts", () => {
    const icons = find("desktop-icons")
    expect(icons.restartExplorer).toBe(true)
    expect(view()).not.toContain("data-restart-bar")

    const changed = reduce(reduce(idle, { type: "ask", id: icons.id, state: "off" }), { type: "answer", setting: icons, reply: { ok: true, state: "off" } })
    expect(changed.pending).toEqual([icons.id])
    const html = view(changed)
    expect(html).toContain("data-restart-bar")
    expect(html).toContain("Restart Explorer")

    const restarted = reduce(changed, { type: "restarted" })
    expect(restarted.pending).toEqual([])
    expect(view(restarted)).not.toContain("data-restart-bar")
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

  it("a change shows at once, and a failed one reverts and says why on its row", () => {
    const s = find("item-checkboxes")
    const asked = reduce(idle, { type: "ask", id: s.id, state: "on" })
    expect(asked.asked[s.id]).toBe("on")
    expect(view(asked)).toContain('aria-label="Checkboxes on files and folders: on"')

    const failed = reduce(asked, { type: "answer", setting: s, reply: { ok: false, message: "Windows did not keep the change" } })
    expect(failed.asked[s.id]).toBeUndefined()
    expect(view(failed)).toContain('aria-label="Checkboxes on files and folders: off"')
    expect(view(failed)).toContain("Windows did not keep the change")
    expect(reduce(failed, { type: "ask", id: s.id, state: "on" }).errors[s.id]).toBeUndefined()
  })

  it("rows show a lock badge only for admin settings, and a select shows its current option", () => {
    const html = view()
    expect(html.match(/Needs admin/g)).toHaveLength(listing.settings.filter((s) => s.needsAdmin).length)
    expect(html).toContain("Combine taskbar buttons: Always")
    expect(html).not.toContain("<select")
  })

  it("search narrows by label, hint or group and drops empty groups", () => {
    expect(sections(listing, "").map((s) => s.group)).toEqual(["Desktop", "Taskbar", "Explorer", "Gaming", "System"])
    expect(sections(listing, "taskbar").flatMap((s) => s.rows.map((r) => r.id))).toContain("taskbar-combine")
    expect(sections(listing, "clipboard").map((s) => s.group)).toEqual(["System"])
    expect(view(idle, "zzz")).toContain("No setting matches")
  })

  it("changes go to setting_set with the id and the state", async () => {
    await setSetting("taskbar-combine", "never")
    expect(tauri.calls).toEqual([["setting_set", { id: "taskbar-combine", state: "never", args: { id: "taskbar-combine", state: "never" } }]])
  })
})
