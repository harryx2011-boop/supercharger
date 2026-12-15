import { describe, expect, it, vi } from "vitest"
import { renderToStaticMarkup } from "react-dom/server"

vi.mock("@tauri-apps/api/core", () => ({ isTauri: () => false, invoke: async () => null }))
vi.mock("@tauri-apps/api/event", () => ({ listen: async () => () => {} }))

const { default: Place } = await import("./Place")
const { fetchSnapshot } = await import("@/lib/live")
const { resolvePlace } = await import("../registry")

async function render(section?: string, extra: Record<string, unknown> = {}) {
  const snap = await fetchSnapshot()
  const live = {
    snap,
    hist: { cpu: [10, 20], gpu: [5, 9], ram: [40, 41], vram: [30, 31], cores: [snap.cpuCores] },
    sensors: { clock: [], temp: [], power: [], fan: [], vram: [] },
    error: null,
    optimize: async () => ({ ok: true as const, freedMb: 0 }),
    ...extra,
  }
  return renderToStaticMarkup(<Place live={live} section={section} />)
}

describe("Dashboard place", () => {
  it("S23: it draws Hardest-working apps, Profile, Level, Health, Now and History as headings, in that order", async () => {
    const html = await render()
    const order = ["Hardest-working apps", "Profile", "Level", "Health", "Now", "History"].map((t) => html.indexOf(`>${t}</h2>`))
    for (const at of order) expect(at).toBeGreaterThanOrEqual(0)
    expect([...order].sort((a, b) => a - b)).toEqual(order)
  })

  it("S23: History is the last section, at the bottom", async () => {
    const html = await render()
    expect(html.lastIndexOf("</h2>")).toBe(html.indexOf(">History</h2>") + ">History".length)
  })

  it("S23: it draws no title, no Sample data marker and no card box", async () => {
    const html = await render()
    expect(html).not.toContain("<h1")
    expect(html).not.toContain("Sample data")
    expect(html).not.toContain("rounded-3xl")
  })

  it("S24: the old Analytics id opens this place with History as its section", async () => {
    expect(resolvePlace("analytics")).toMatchObject({ place: { id: "dashboard" }, section: "analytics" })
    const html = await render("analytics")
    expect(html).toContain('id="history"')
  })

  it("S25: Now keeps CPU, GPU, VRAM and Memory with their numbers, and the Optimize action", async () => {
    const html = await render()
    for (const t of ["CPU", "GPU", "VRAM", "Memory"]) expect(html).toContain(`>${t}<`)
    expect(html).toContain(">Optimize<")
    for (const l of ["Uptime", "Processes", "CPU clock", "Disk read", "Disk write", "Download", "Upload", "GPU core", "GPU memory", "Fan"]) expect(html).toContain(`>${l}<`)
  })

  it("S25: a machine with no GPU says so and does not draw NaN", async () => {
    const snap = await fetchSnapshot()
    const html = await render(undefined, { snap: { ...snap, gpu: null } })
    expect(html).toContain("No NVIDIA GPU found")
    expect(html).not.toContain("NaN")
  })

  it("S26: at most one yellow action is drawn on the first screen", async () => {
    const html = await render()
    expect(html.match(/bg-primary px-4/g)?.length ?? 0).toBeLessThanOrEqual(1)
  })
})
