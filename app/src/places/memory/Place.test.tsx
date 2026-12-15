import { describe, expect, it, vi } from "vitest"
import { renderToStaticMarkup } from "react-dom/server"

vi.mock("@tauri-apps/api/core", () => ({ isTauri: () => false, invoke: async () => null }))
vi.mock("@tauri-apps/api/event", () => ({ listen: async () => () => {} }))

const { default: Place } = await import("./Place")
const { fetchSnapshot } = await import("@/lib/live")

async function render(extra: Record<string, unknown> = {}) {
  const snap = await fetchSnapshot()
  const live = {
    snap,
    hist: { cpu: [], gpu: [], ram: [10, 20, 30], vram: [], cores: [] },
    sensors: { clock: [], temp: [], power: [], fan: [], vram: [] },
    error: null,
    optimize: async () => ({ ok: true as const, freedMb: 0 }),
    ...extra,
  }
  return { html: renderToStaticMarkup(<Place live={live} />), snap }
}

describe("Memory place", () => {
  it("S3: it draws Composition, Last minute and Apps by memory as headings, in that order", async () => {
    const { html } = await render()
    const at = (t: string) => html.indexOf(`>${t}</h2>`)
    expect(at("Composition")).toBeGreaterThanOrEqual(0)
    expect(at("Last minute")).toBeGreaterThan(at("Composition"))
    expect(at("Apps by memory")).toBeGreaterThan(at("Last minute"))
  })

  it("S3: it draws no title of its own, no Sample data marker and no card box", async () => {
    const { html } = await render()
    expect(html).not.toContain("<h1")
    expect(html).not.toContain("Sample data")
    expect(html).not.toContain("rounded-3xl")
  })

  it("S4: the three parts and what they mean are rows, with the GB at the right edge", async () => {
    const { html } = await render()
    for (const name of ["Apps", "Cache", "Free"]) expect(html).toContain(`>${name}</`)
    expect(html).toContain("Empty memory, ready straight away.")
    expect(html).toContain("Memory split:")
  })

  it("S5: every app in the snapshot is a row, named, with its memory", async () => {
    const { html, snap } = await render()
    for (const p of snap.procs) expect(html).toContain(`>${p.name}</`)
    expect(html.match(/data-app-row/g)?.length).toBe(snap.procs.length)
  })

  it("S5: a 60 character process name is cut with an ellipsis and keeps its full name as a title", async () => {
    const long = "ExtremelyLongProcessNameThatKeepsGoingAndGoingAndGoing-1234567890"
    const snap = await fetchSnapshot()
    const { html } = await render({ snap: { ...snap, procs: [{ name: long, bytes: 3 * 1024 ** 3, cpu: null }] } })
    expect(html).toContain(`title="${long}"`)
    expect(html).toContain("truncate")
  })

  it("S5: no app list shows a calm empty line, not a blank gap", async () => {
    const snap = await fetchSnapshot()
    const { html } = await render({ snap: { ...snap, procs: [] } })
    expect(html).toContain("No apps reported yet.")
  })
})
