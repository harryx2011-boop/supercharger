import { describe, expect, it, vi } from "vitest"
import { renderToStaticMarkup } from "react-dom/server"

vi.mock("@tauri-apps/api/core", () => ({ isTauri: () => false, invoke: async () => null }))
vi.mock("@tauri-apps/api/event", () => ({ listen: async () => () => {} }))

const { HealthRows, sampleHealth } = await import("./HealthSection")
const { BeforeAfterRows } = await import("./BeforeAfterRows")
const { profileLine } = await import("./ProfileSection")
const { ProfilesSheet } = await import("./ProfilesSheet")
const { LevelSection } = await import("./LevelSection")
const { sampleProfiles } = await import("@/features/dashboard/profiles")

describe("health", () => {
  it("S27: each check is a row with its status as a word, worst first, and a fix only where there is one", () => {
    const items = sampleHealth().items
    const html = renderToStaticMarkup(<HealthRows items={items} onFix={() => {}} />)
    expect(html.indexOf("Needs a fix")).toBeLessThan(html.indexOf("Needs a look"))
    expect(html.indexOf("Needs a look")).toBeLessThan(html.indexOf("Healthy"))
    expect(html.match(/<button/g)).toHaveLength(items.filter((i) => i.fix).length)
    for (const i of items) expect(html).toContain(i.title)
  })
})

describe("profile", () => {
  it("S28: the row says which profile is on, or why none is", () => {
    expect(profileLine(null).line).toBe("Reading profiles…")
    expect(profileLine({ kind: "unbuilt", name: "profiles_get" }).line).toContain("next Supercharger update")
    expect(profileLine({ kind: "error", message: "boom" }).line).toBe("Could not read profiles: boom")
    expect(profileLine({ kind: "sample", data: sampleProfiles() }).line).toMatch(/^Gaming is on for Fortnite since /)
    expect(profileLine({ kind: "sample", data: { ...sampleProfiles(), enabled: false } }).line).toContain("Profiles are off")
    expect(profileLine({ kind: "sample", data: { ...sampleProfiles(), service: false } }).line).toContain("service, which is not running")
    expect(profileLine({ kind: "sample", data: { ...sampleProfiles(), active: null } }).line).toContain("No profile is on")
  })

  it("S28: the editor is closed until asked for", () => {
    expect(renderToStaticMarkup(<ProfilesSheet open={false} onOpenChange={() => {}} data={sampleProfiles()} onSaved={() => {}} />)).toBe("")
  })
})

describe("level", () => {
  it("S29: the level section opens with its heading and loading rows while the applied level is read", () => {
    const html = renderToStaticMarkup(<LevelSection />)
    expect(html).toContain(">Level</h2>")
    expect(html).toContain('aria-label="Loading"')
  })

  it("S29: nothing is drawn for a measurement that has not started", () => {
    expect(renderToStaticMarkup(<BeforeAfterRows state={{ phase: "idle", before: null, after: null, sample: false, note: null }} />)).toBe("")
  })

  it("S29: a measurement in progress says which step it is on", () => {
    const html = renderToStaticMarkup(<BeforeAfterRows state={{ phase: "settle", before: null, after: null, sample: false, note: null }} />)
    expect(html).toContain("Letting the PC settle")
  })

  it("S29: a failed change shows its reason as an alert, not a table", () => {
    const html = renderToStaticMarkup(<BeforeAfterRows state={{ phase: "done", before: null, after: null, sample: false, note: "Windows refused the change." }} />)
    expect(html).toContain('role="alert"')
    expect(html).toContain("Windows refused the change.")
  })

  it("S29: a finished measurement lists each reading before and after, with the change as a word", () => {
    const m = { latencyUs: 500, cpuScore: 1000, gpuGflops: null, memUsedGb: 10, procs: 200, cpuPct: 5 }
    const html = renderToStaticMarkup(<BeforeAfterRows state={{ phase: "done", before: m, after: { ...m, latencyUs: 400, cpuScore: 900 }, sample: false, note: null }} />)
    expect(html).toContain("Timer latency")
    expect(html).toContain(">Before<")
    expect(html).toContain("Better")
    expect(html).toContain("Worse")
  })
})
