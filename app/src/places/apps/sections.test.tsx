import { describe, expect, it, vi } from "vitest"
import { renderToStaticMarkup } from "react-dom/server"

vi.mock("@tauri-apps/api/core", () => ({ isTauri: () => false, invoke: async () => null }))
vi.mock("@tauri-apps/api/event", () => ({ listen: async () => () => {} }))
vi.mock("@tauri-apps/plugin-opener", () => ({ openPath: async () => {} }))

const { ServicesSection } = await import("./ServicesSection")
const { TasksSection } = await import("./TasksSection")
const { StoreSection } = await import("./StoreSection")
const { StartupSection } = await import("./StartupSection")

describe("Apps sections, first paint", () => {
  it("S17: Services opens with search, the tag choice, the bloat review and loading rows", () => {
    const html = renderToStaticMarkup(<ServicesSection />)
    expect(html).toContain('placeholder="Search services"')
    expect(html).toContain('aria-label="Tag"')
    expect(html).toContain("Review the bloat list")
    expect(html).toContain('aria-label="Loading"')
  })

  it("S17: Scheduled tasks opens with search, the owner choice, a reread button and loading rows", () => {
    const html = renderToStaticMarkup(<TasksSection />)
    expect(html).toContain('placeholder="Search scheduled tasks"')
    expect(html).toContain('aria-label="Owner"')
    expect(html).toContain('aria-label="Read the list again"')
    expect(html).toContain('aria-label="Loading"')
  })

  it("S17: Store apps opens with search, the tag choice, Tick safe apps and a disabled Remove", () => {
    const html = renderToStaticMarkup(<StoreSection />)
    expect(html).toContain('placeholder="Search apps"')
    expect(html).toContain("Tick safe apps")
    expect(html).toMatch(/disabled=""[^>]*>Remove</)
  })

  it("S17: Startup opens with loading rows and the Boot time heading", () => {
    const html = renderToStaticMarkup(<StartupSection />)
    expect(html).toContain(">Boot time</h2>")
    expect(html).toContain('aria-label="Loading"')
  })

  it("S17: no section draws a Sample data marker", () => {
    for (const el of [<ServicesSection key="a" />, <TasksSection key="b" />, <StoreSection key="c" />, <StartupSection key="d" />]) {
      expect(renderToStaticMarkup(el)).not.toContain("Sample data")
    }
  })
})
