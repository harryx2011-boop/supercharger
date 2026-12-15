import { describe, expect, it } from "vitest"
import { bloatChanges, defaultBloat, filterServices, sampleBloat, sampleServices, serviceAsk } from "./services"

describe("services data (quality-13)", () => {
  it("filters services by tag and by name or display name", () => {
    const list = sampleServices()
    const safe = filterServices(list, "", "safe")
    expect(safe.length).toBeGreaterThan(0)
    expect(safe.every((s) => s.tag === "safe")).toBe(true)
    expect(filterServices(list, list[0].name.toUpperCase(), null).some((s) => s.name === list[0].name)).toBe(true)
    expect(filterServices(list, "", "leave_on").every((s) => s.tag === "leave_on")).toBe(true)
  })

  it("a start-type change names both values; stopping a leave-on service is destructive and warns", () => {
    const s = { name: "x", display: "Example", state: "running" as const, startType: "auto" as const, tag: "caution" as const, critical: false }
    const type = serviceAsk(s, { startType: "manual" })
    expect(type.title).toBe("Set Example to Manual?")
    expect(type.body).toContain("changes from Automatic to Manual")
    expect(type.body).toContain("Some apps or devices may need it.")
    expect(type.destructive).toBe(false)
    const stop = serviceAsk({ ...s, tag: "leave_on" }, { state: "stopped" })
    expect(stop.title).toBe("Stop Example?")
    expect(stop.body).toContain("leave this one on")
    expect(stop.destructive).toBe(true)
  })

  it("bloat defaults pick only safe services that differ from their recommended type, and ignore unpicked rows", () => {
    const list = sampleBloat()
    const picked = defaultBloat(list)
    expect(picked.size).toBeGreaterThan(0)
    for (const b of list) {
      if (picked.has(b.name)) {
        expect(b.tag).toBe("safe")
        expect(b.startType).not.toBe(b.recommended)
      }
    }
    const changes = bloatChanges(list, picked)
    expect(changes.map((c) => c.name).sort()).toEqual([...picked].sort())
    expect(bloatChanges(list, new Set())).toHaveLength(0)
    const first = list[0]
    const same = bloatChanges([{ ...first, startType: first.recommended }], new Set([first.name]))
    expect(same).toHaveLength(0)
  })
})
