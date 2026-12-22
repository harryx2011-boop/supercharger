import { beforeEach, describe, expect, it, vi } from "vitest"
import { renderToStaticMarkup } from "react-dom/server"

const tauri = { calls: [] as [string, Record<string, unknown>][] }
vi.mock("@tauri-apps/api/core", () => ({ isTauri: () => true, invoke: async (n: string, a: Record<string, unknown>) => (tauri.calls.push([n, a]), { ok: true, batchId: "b1" }) }))
vi.mock("@tauri-apps/api/event", () => ({ listen: async () => () => {} }))

const { applyBloat, bloatChanges, defaultBloat, filterServices, sampleBloat, sampleServices, serviceAsk, setService } = await import("./services")
const { ServicesTable } = await import("./ServicesTable")
const { TooltipProvider } = await import("@/components/ui/tooltip")

describe("services", () => {
  beforeEach(() => void (tauri.calls = []))

  it("U6: the Services section shows each service's Safe, Caution or Leave on tag", () => {
    const html = renderToStaticMarkup(
      <TooltipProvider>
        <ServicesTable services={sampleServices()} onChange={() => {}} busy={null} />
      </TooltipProvider>,
    )
    for (const tag of ["Safe", "Caution", "Leave on"]) expect(html).toContain(`>${tag}<`)
    expect(html).toContain("Xbox Live Auth Manager")
  })

  it("U6: a critical service has no stop or startup controls", () => {
    const crit = sampleServices().filter((s) => s.critical)
    const html = renderToStaticMarkup(
      <TooltipProvider>
        <ServicesTable services={crit} onChange={() => {}} busy={null} />
      </TooltipProvider>,
    )
    expect(html).not.toContain("data-service-action")
    expect(html).toContain("Windows needs it")
  })

  it("U6: search and tag filters narrow the list", () => {
    const all = sampleServices()
    expect(filterServices(all, "xbox", null).every((s) => /xbox/i.test(s.display + s.name))).toBe(true)
    expect(filterServices(all, "", "safe").every((s) => s.tag === "safe")).toBe(true)
  })

  it("U6: each change says what it does first", () => {
    const s = sampleServices().find((x) => x.tag === "leave_on" && !x.critical)!
    const ask = serviceAsk(s, { startType: "disabled" })
    expect(ask.title).toContain(s.display)
    expect(ask.body).toMatch(/Safety page/)
    expect(ask.body).toMatch(/leave/i)
  })

  it("U6: the bloat list applies as one reviewed batch through services_apply", async () => {
    const bloat = sampleBloat()
    const picked = defaultBloat(bloat)
    expect([...picked].every((n) => bloat.find((b) => b.name === n)!.tag === "safe")).toBe(true)
    const changes = bloatChanges(bloat, picked)
    await applyBloat(changes)
    expect(tauri.calls).toHaveLength(1)
    expect(tauri.calls[0][0]).toBe("services_apply")
    expect(tauri.calls[0][1].changes).toEqual(changes)
  })

  it("U6: one change goes through service_set", async () => {
    await setService("Fax", { startType: "manual" })
    expect(tauri.calls.map(([n, a]) => [n, a.name, a.startType])).toEqual([["service_set", "Fax", "manual"]])
  })
})
