import { describe, expect, it, vi } from "vitest"
import { renderToStaticMarkup } from "react-dom/server"

vi.mock("@tauri-apps/api/core", () => ({ isTauri: () => false, invoke: async () => null }))
vi.mock("@tauri-apps/api/event", () => ({ listen: async () => () => {} }))

const { CulpritRows } = await import("./CulpritRows")
const { CulpritsSection } = await import("./CulpritsSection")
const { sampleCulprits } = await import("@/features/dashboard/culprits")

const draw = (rows = sampleCulprits()) => renderToStaticMarkup(<CulpritRows rows={rows} onFix={() => {}} />)

describe("hardest-working apps", () => {
  it("S21: every culprit is one ruled row with its name, its five readings and exactly one fix button", () => {
    const rows = sampleCulprits()
    const html = draw(rows)
    for (const c of rows) {
      expect(html).toContain(`>${c.app}<`)
      expect(html).toContain(`>${c.fix.label}<`)
    }
    expect(html.match(/<button/g)).toHaveLength(rows.length)
    for (const l of ["CPU", "RAM", "Disk", "GPU", "VRAM"]) expect(html).toContain(`aria-label="${l}"`)
  })

  it("S21: it is not a card grid: no card box, no badge, no pill", () => {
    const html = draw()
    expect(html).not.toContain("rounded-3xl")
    expect(html).not.toContain("rounded-full")
  })

  it("S21: a 60 character app name is cut and keeps its full name as a title", () => {
    const long = "AnExtremelyLongApplicationNameThatKeepsGoingAndGoing-0123456789"
    const html = draw([{ ...sampleCulprits()[0], app: long }])
    expect(html).toContain(`title="${long}"`)
    expect(html).toContain("truncate")
  })

  it("S21: the section opens with a heading and loading rows, then the rows", () => {
    const html = renderToStaticMarkup(<CulpritsSection />)
    expect(html).toContain(">Hardest-working apps</h2>")
    expect(html).toContain('aria-label="Loading"')
  })
})
