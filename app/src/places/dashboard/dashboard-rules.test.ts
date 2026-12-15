import { describe, expect, it } from "vitest"
import { sampleCulprits } from "@/features/dashboard/culprits"
import { fetchSnapshot } from "@/lib/live"
import { culpritSentence, CULPRIT_COLUMNS, HEALTH_WORD, LEVEL_OPTIONS, PLAN, readings, scrollTarget, sortHealth, type HealthItem } from "./dashboard-rules"

const item = (id: string, level: HealthItem["level"]): HealthItem => ({ id, level, title: id, detail: "" })

describe("dashboard rules", () => {
  it("S18: the old Analytics id opens History, every other id opens nothing further down", () => {
    expect(scrollTarget("analytics")).toBe("history")
    expect(scrollTarget(undefined)).toBeNull()
    expect(scrollTarget("dashboard")).toBeNull()
  })

  it("S19: the four levels keep their names and each has a plan line", () => {
    expect(LEVEL_OPTIONS.map((o) => o.label)).toEqual(["Quiet", "Balanced", "Max", "Surge"])
    for (const o of LEVEL_OPTIONS) expect(PLAN[o.id].length).toBeGreaterThan(5)
  })

  it("S20: health lists the worst first and keeps the order inside a level", () => {
    const sorted = sortHealth([item("a", "good"), item("b", "warn"), item("c", "bad"), item("d", "warn")])
    expect(sorted.map((i) => i.id)).toEqual(["c", "b", "d", "a"])
  })

  it("S20: every health level is a word", () => {
    expect(Object.values(HEALTH_WORD)).toEqual(["Healthy", "Needs a look", "Needs a fix"])
  })

  it("S21: a culprit's line names its processes, says when it grows, then gives the reasons", () => {
    const grown = sampleCulprits().find((c) => c.growing && c.pids.length > 1)
    if (grown) {
      const s = culpritSentence(grown)
      expect(s.startsWith(`${grown.pids.length} processes`)).toBe(true)
      expect(s).toContain("Growing")
    }
    const one = { ...sampleCulprits()[0], pids: [1], growing: false, reasons: ["14% CPU in the background"] }
    expect(culpritSentence(one)).toBe("14% CPU in the background")
  })

  it("S21: a culprit has the five readings the old list showed", () => {
    expect(CULPRIT_COLUMNS.map((c) => c.label)).toEqual(["CPU", "RAM", "Disk", "GPU", "VRAM"])
    const c = sampleCulprits()[0]
    for (const col of CULPRIT_COLUMNS) expect(col.cell(c)).toBeTruthy()
  })

  it("S22: the ten readings of the old strips are all kept", async () => {
    const r = readings(await fetchSnapshot())
    expect(r.map((x) => x.label)).toEqual(["Uptime", "Processes", "CPU clock", "Disk read", "Disk write", "Download", "Upload", "GPU core", "GPU memory", "Fan"])
    for (const x of r) expect(x.value).toBeTruthy()
  })
})
