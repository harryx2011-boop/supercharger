import { describe, expect, it, vi } from "vitest"
import { renderToStaticMarkup } from "react-dom/server"

vi.mock("@tauri-apps/api/core", () => ({ isTauri: () => false, invoke: async () => null }))
vi.mock("@tauri-apps/api/event", () => ({ listen: async () => () => {} }))

const { TabBar } = await import("./TabBar")

const buttons = (html: string) => html.match(/<button[^>]*>/g) ?? []

describe("TabBar (v0.5 B4)", () => {
  it("marks the open bar tab as the current page and leaves More unlit", () => {
    const html = renderToStaticMarkup(<TabBar active="tweaks" />)
    const current = buttons(html).filter((b) => b.includes('aria-current="page"'))
    expect(current).toHaveLength(1)
    expect(html).toMatch(/aria-current="page"[^>]*>.*?Tweaks/)
    const more = buttons(html).find((b) => b.includes("aria-haspopup"))!
    expect(more).not.toContain("text-foreground")
  })

  it("lights More when the open tab lives under it", () => {
    const html = renderToStaticMarkup(<TabBar active="storage" />)
    const more = buttons(html).find((b) => b.includes("aria-haspopup"))!
    expect(more).toContain("text-foreground")
    expect(more).toContain('aria-expanded="false"')
  })

  it("is hidden above 760 px and shows as a five-column bar below", () => {
    const html = renderToStaticMarkup(<TabBar active="dashboard" />)
    expect(html).toMatch(/<nav[^>]*class="[^"]*\bhidden\b[^"]*max-\[760px\]:grid/)
    expect(html).toContain("grid-cols-5")
  })
})
