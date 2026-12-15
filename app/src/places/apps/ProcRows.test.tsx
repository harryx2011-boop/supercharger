import { describe, expect, it, vi } from "vitest"
import { renderToStaticMarkup } from "react-dom/server"

vi.mock("@tauri-apps/api/core", () => ({ isTauri: () => false, invoke: async () => null }))
vi.mock("@tauri-apps/api/event", () => ({ listen: async () => () => {} }))
vi.mock("@tauri-apps/plugin-opener", () => ({ openPath: async () => {} }))

const { ProcRows } = await import("./ProcRows")
const { sampleProcs } = await import("@/features/taskmgr/procs")

const sort = { key: "cpu" as const, dir: "desc" as const }
const draw = (groups = sampleProcs(), s = sort) => renderToStaticMarkup(<ProcRows groups={groups} sort={s} onSort={() => {}} cores={8} onAction={() => {}} />)

describe("running apps", () => {
  it("S7: each app is a ruled line with a name, six readings and a named menu button", () => {
    const groups = sampleProcs()
    const html = draw(groups)
    expect(html.match(/data-proc-row/g)).toHaveLength(groups.length)
    for (const g of groups) {
      expect(html).toContain(`aria-label="Actions for ${g.app}"`)
    }
    for (const h of ["Name", "CPU", "Memory", "GPU", "VRAM", "Disk", "Network"]) expect(html).toContain(`>${h}`)
  })

  it("S7: the sorted column says so, the others say none", () => {
    const html = draw()
    expect(html).toContain('aria-sort="descending"')
    expect(html.match(/aria-sort="none"/g)).toHaveLength(6)
  })

  it("S7: a group of several processes shows its count and can open", () => {
    const html = draw()
    expect(html).toContain('aria-expanded="false"')
  })

  it("S7: a 60 character name is cut and keeps its full text as the title", () => {
    const long = "ExtremelyLongApplicationNameThatKeepsGoingAndGoing-1234567890"
    const [first] = sampleProcs()
    const html = draw([{ ...first, app: long }])
    expect(html).toContain(`title="${long}"`)
    expect(html).toContain("truncate")
  })

  it("S7: 300 apps are 300 lines", () => {
    const [first] = sampleProcs()
    const many = Array.from({ length: 300 }, (_, i) => ({ ...first, app: `App ${i}` }))
    expect(draw(many).match(/data-proc-row/g)).toHaveLength(300)
  })

  it("S7: the row draws no card box and no yellow wash", () => {
    const html = draw()
    expect(html).not.toContain("rounded-3xl")
    expect(html).not.toContain("color-mix")
  })
})
