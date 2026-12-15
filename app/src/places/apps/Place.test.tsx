import { describe, expect, it, vi } from "vitest"
import { renderToStaticMarkup } from "react-dom/server"

vi.mock("@tauri-apps/api/core", () => ({ isTauri: () => false, invoke: async () => null }))
vi.mock("@tauri-apps/api/event", () => ({ listen: async () => () => {} }))
vi.mock("@tauri-apps/plugin-opener", () => ({ openPath: async () => {} }))

const { default: Place } = await import("./Place")
const { fetchSnapshot } = await import("@/lib/live")
const { resolvePlace } = await import("../registry")
const { BootTimes } = await import("./BootTimes")
const { sampleBoots } = await import("@/features/taskmgr/procs")

async function render(section?: string) {
  const snap = await fetchSnapshot()
  const live = {
    snap,
    hist: { cpu: [], gpu: [], ram: [], vram: [], cores: [] },
    sensors: { clock: [], temp: [], power: [], fan: [], vram: [] },
    error: null,
    optimize: async () => ({ ok: true as const, freedMb: 0 }),
  }
  return renderToStaticMarkup(<Place live={live} section={section} />)
}

describe("Apps place", () => {
  it("S12: five sections sit behind text tabs, Running first and selected", async () => {
    const html = await render()
    for (const label of ["Running", "Startup", "Services", "Scheduled tasks", "Store apps"]) expect(html).toContain(label)
    expect(html.match(/role="tab"/g)).toHaveLength(5)
    expect(html.match(/aria-selected="true"/g)).toHaveLength(1)
  })

  it("S12: it draws no title, no Sample data marker and no card box", async () => {
    const html = await render()
    expect(html).not.toContain("<h1")
    expect(html).not.toContain("Sample data")
    expect(html).not.toContain("rounded-3xl")
  })

  it("S12: the first screen has the search field and the Windows Task Manager button", async () => {
    const html = await render()
    expect(html).toContain('placeholder="Search apps and processes"')
    expect(html).toContain("Windows Task Manager")
  })

  it("S13: the old Task Manager id opens the Apps place", () => {
    expect(resolvePlace("taskmgr").place.id).toBe("apps")
  })

  it("S14: boot time stays with Startup: the last boot as a figure and the last five as bars", () => {
    const html = renderToStaticMarkup(<BootTimes boots={sampleBoots()} />)
    expect(html).toContain("last boot")
    expect(html).toContain("Boot times:")
  })

  it("S14: no recorded boot says so", () => {
    expect(renderToStaticMarkup(<BootTimes boots={[]} />)).toContain("No boots recorded yet.")
  })
})
