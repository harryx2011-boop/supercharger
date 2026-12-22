import { describe, expect, it, vi } from "vitest"
import { renderToStaticMarkup } from "react-dom/server"

vi.mock("@tauri-apps/api/core", () => ({ isTauri: () => false, invoke: async () => null }))
vi.mock("@tauri-apps/api/event", () => ({ listen: async () => () => {} }))

const { DashboardScreen } = await import("./DashboardScreen")
const { fetchSnapshot } = await import("@/lib/live")
const { TooltipProvider } = await import("@/components/ui/tooltip")

describe("Dashboard", () => {
  it("U1: the Dashboard opens on the culprit list, with the dial and health below", async () => {
    const snap = await fetchSnapshot()
    const live = { snap, hist: { cpu: [], gpu: [], ram: [], vram: [], cores: [] }, sensors: { clock: [], temp: [], power: [], fan: [], vram: [] }, error: null, optimize: async () => ({ ok: true as const, freedMb: 0 }) }
    const html = renderToStaticMarkup(
      <TooltipProvider>
        <DashboardScreen live={live} />
      </TooltipProvider>,
    )
    const at = (s: string) => html.indexOf(s)
    expect(at('data-focus-id="culprits"')).toBeGreaterThanOrEqual(0)
    expect(at('aria-label="Performance level"')).toBeGreaterThan(at('data-focus-id="culprits"'))
    expect(at("Health")).toBeGreaterThan(at('data-focus-id="culprits"'))
  })
})
