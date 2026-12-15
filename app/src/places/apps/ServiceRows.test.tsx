import { beforeEach, describe, expect, it, vi } from "vitest"
import { renderToStaticMarkup } from "react-dom/server"

const tauri = { calls: [] as [string, Record<string, unknown>][] }
vi.mock("@tauri-apps/api/core", () => ({ isTauri: () => true, invoke: async (n: string, a: Record<string, unknown>) => (tauri.calls.push([n, a]), { ok: true, batchId: "b1" }) }))
vi.mock("@tauri-apps/api/event", () => ({ listen: async () => () => {} }))

const { applyBloat, bloatChanges, defaultBloat, filterServices, sampleBloat, sampleServices, serviceAsk, setService } = await import("@/features/taskmgr/services")
const { ServiceRows } = await import("./ServiceRows")

describe("services", () => {
  beforeEach(() => void (tauri.calls = []))

  it("S15: each service shows its Safe, Caution or Leave on word", () => {
    const html = renderToStaticMarkup(<ServiceRows services={sampleServices()} onChange={() => {}} busy={null} />)
    for (const tag of ["Safe", "Caution", "Leave on"]) expect(html).toContain(`>${tag}<`)
    expect(html).toContain("Xbox Live Auth Manager")
  })

  it("S15: a critical service has no stop or startup controls", () => {
    const crit = sampleServices().filter((s) => s.critical)
    const html = renderToStaticMarkup(<ServiceRows services={crit} onChange={() => {}} busy={null} />)
    expect(html).not.toContain("data-service-action")
    expect(html).toContain("Windows needs it")
  })

  it("S15: a running service offers Stop and a stopped one offers Start", () => {
    const list = sampleServices().filter((s) => !s.critical)
    const running = list.find((s) => s.state === "running")!
    const stopped = list.find((s) => s.state === "stopped" && s.startType !== "disabled")
    expect(renderToStaticMarkup(<ServiceRows services={[running]} onChange={() => {}} busy={null} />)).toContain('data-service-action="stop"')
    if (stopped) expect(renderToStaticMarkup(<ServiceRows services={[stopped]} onChange={() => {}} busy={null} />)).toContain('data-service-action="start"')
  })

  it("S15: search and tag filters narrow the list", () => {
    const all = sampleServices()
    expect(filterServices(all, "xbox", null).every((s) => /xbox/i.test(s.display + s.name))).toBe(true)
    expect(filterServices(all, "", "safe").every((s) => s.tag === "safe")).toBe(true)
  })

  it("S15: each change says what it does first", () => {
    const s = sampleServices().find((x) => x.tag === "leave_on" && !x.critical)!
    const ask = serviceAsk(s, { startType: "disabled" })
    expect(ask.title).toContain(s.display)
    expect(ask.body).toMatch(/Safety page/)
    expect(ask.body).toMatch(/leave/i)
  })

  it("S15: the bloat list applies as one reviewed batch through services_apply", async () => {
    const bloat = sampleBloat()
    const picked = defaultBloat(bloat)
    expect([...picked].every((n) => bloat.find((b) => b.name === n)!.tag === "safe")).toBe(true)
    const changes = bloatChanges(bloat, picked)
    await applyBloat(changes)
    expect(tauri.calls).toHaveLength(1)
    expect(tauri.calls[0][0]).toBe("services_apply")
    expect(tauri.calls[0][1].changes).toEqual(changes)
  })

  it("S15: one change goes through service_set", async () => {
    await setService("Fax", { startType: "manual" })
    expect(tauri.calls.map(([n, a]) => [n, a.name, a.startType])).toEqual([["service_set", "Fax", "manual"]])
  })

  it("S15: a 300 service list draws 300 rows", () => {
    const [first] = sampleServices()
    const many = Array.from({ length: 300 }, (_, i) => ({ ...first, name: `svc${i}`, display: `Service ${i}` }))
    expect(renderToStaticMarkup(<ServiceRows services={many} onChange={() => {}} busy={null} />).match(/Service \d+/g)?.length).toBeGreaterThanOrEqual(300)
  })
})
