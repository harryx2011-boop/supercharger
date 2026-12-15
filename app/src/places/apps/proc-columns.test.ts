import { describe, expect, it } from "vitest"
import { sampleProcs } from "@/features/taskmgr/procs"
import { isBusy, PRIORITIES, PROC_COLUMNS, PROC_GRID, tabForFocus } from "./proc-columns"

describe("process columns", () => {
  it("S7: the six readings keep their order and each has a label, a width and a formatter", () => {
    expect(PROC_COLUMNS.map((c) => c.label)).toEqual(["CPU", "Memory", "GPU", "VRAM", "Disk", "Network"])
    const g = sampleProcs()[0]
    for (const c of PROC_COLUMNS) {
      expect(c.width).toBeGreaterThan(0)
      expect(typeof c.cell(g)).toBe("string")
    }
  })

  it("S7: the shared grid has the name, six readings and the menu", () => {
    expect(PROC_GRID.split(" ")).toHaveLength(1 + PROC_COLUMNS.length + 1)
    expect(PROC_GRID.startsWith("minmax(0,1fr)")).toBe(true)
  })

  it("S7: only a reading above a quarter of its scale counts as busy", () => {
    const cpu = PROC_COLUMNS[0]
    const g = sampleProcs()[0]
    expect(isBusy(cpu, { ...g, cpu: 40 })).toBe(true)
    expect(isBusy(cpu, { ...g, cpu: 2 })).toBe(false)
  })

  it("S8: the priority menu offers five levels with Low last", () => {
    expect(PRIORITIES.map((p) => p.label)).toEqual(["High", "Above normal", "Normal", "Below normal", "Low"])
  })

  it("S9: old focus ids open the section that holds them", () => {
    expect(tabForFocus("app:Chrome")).toBe("running")
    expect(tabForFocus("services")).toBe("services")
    expect(tabForFocus("tasks")).toBe("tasks")
    expect(tabForFocus("apps")).toBe("store")
    expect(tabForFocus("startup")).toBe("startup")
    expect(tabForFocus("nonsense")).toBeNull()
    expect(tabForFocus(null)).toBeNull()
  })
})
