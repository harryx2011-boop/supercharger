import { describe, expect, it } from "vitest"
import {
  EXPERT_KEY, HISTORY_TAB, emptyState, SETTINGS_TAB, effectiveRisk, hiddenMatches, readExpert, riskOf, riskOptions, tabCounts, tabsFor, tweakRows,
  type Filters,
} from "./filter"
import { HIGH_COUNT, catalog } from "./testData"

const all = catalog()
const f = (over: Partial<Filters> = {}): Filters => ({ tab: "all", q: "", risk: "any", expert: false, ...over })

describe("optimize filter", () => {
  it("S6: each tab count equals the tweaks of that category after search and risk, and All equals the list", () => {
    const counts = tabCounts(all, f({ expert: true }))
    expect(counts.all).toBe(all.length)
    for (const c of ["Gaming", "Latency", "Power", "Windows", "Privacy", "Network", "AI/CUDA"]) {
      expect(counts[c]).toBe(all.filter((t) => t.category === c).length)
    }
    const searched = tabCounts(all, f({ expert: true, q: "Latency tweak 3" }))
    expect(searched.Latency).toBe(tweakRows(all, f({ expert: true, tab: "Latency", q: "Latency tweak 3" })).length)
    expect(searched.Gaming).toBe(0)
    const medium = tabCounts(all, f({ expert: true, risk: "medium" }))
    expect(medium.all).toBe(all.filter((t) => riskOf(t) === "medium").length)
  })

  it("S6: tabs run All, the seven categories, a divider, Windows settings with its count, History last with no count", () => {
    const tabs = tabsFor(all, f(), 19)
    expect(tabs.map((t) => t.id)).toEqual(["all", "Gaming", "Latency", "Power", "Windows", "Privacy", "Network", "AI/CUDA", SETTINGS_TAB, HISTORY_TAB])
    expect(tabs.find((t) => t.id === "AI/CUDA")?.label).toBe("AI and CUDA")
    const settings = tabs.find((t) => t.id === SETTINGS_TAB)!
    expect(settings).toMatchObject({ label: "Windows settings", count: 19, dividerBefore: true })
    expect(tabs[tabs.length - 1]).toEqual({ id: HISTORY_TAB, label: "History" })
  })

  it("S12: a search that matches nothing lists no rows", () => {
    expect(tweakRows(all, f({ tab: "Latency", q: "zzz" }))).toEqual([])
    expect(tweakRows(all, f({ tab: "Latency", q: "" })).length).toBeGreaterThan(0)
  })

  it("S12: a search that only matches expert tweaks counts them while Expert is off", () => {
    const high = all.find((t) => t.expert)!
    expect(tweakRows(all, f({ q: high.name })).some((t) => t.id === high.id)).toBe(false)
    expect(hiddenMatches(all, f({ q: high.name }))).toBe(1)
    expect(hiddenMatches(all, f({ q: high.name, expert: true }))).toBe(0)
    expect(hiddenMatches(all, f({ q: "" }))).toBe(0)
  })

  it("S13: Medium shows only medium rows, and the tab counts follow", () => {
    const rows = tweakRows(all, f({ risk: "medium" }))
    expect(rows.length).toBeGreaterThan(0)
    expect(rows.every((t) => riskOf(t) === "medium")).toBe(true)
    expect(tabCounts(all, f({ risk: "medium" })).all).toBe(rows.length)
  })

  it("S13: with Expert on, High shows the 17 high-risk rows", () => {
    expect(riskOptions(true).map((o) => o.id)).toContain("high")
    expect(tweakRows(all, f({ risk: "high", expert: true }))).toHaveLength(HIGH_COUNT)
  })

  it("S23: with Expert off no high-risk row is listed, All is the list minus 17 and the Risk group has no High", () => {
    expect(all.filter((t) => riskOf(t) === "high")).toHaveLength(HIGH_COUNT)
    const rows = tweakRows(all, f())
    expect(rows.some((t) => riskOf(t) === "high")).toBe(false)
    expect(tabCounts(all, f()).all).toBe(all.length - HIGH_COUNT)
    expect(riskOptions(false).map((o) => o.id)).toEqual(["any", "low", "medium"])
  })

  it("S23: with Expert on the 17 rows are listed and counted, and High appears", () => {
    expect(tweakRows(all, f({ expert: true }))).toHaveLength(all.length)
    expect(tabCounts(all, f({ expert: true })).all).toBe(all.length)
    expect(riskOptions(true).map((o) => o.label)).toEqual(["Any risk", "Low", "Medium", "High"])
  })

  it("S23: turning Expert off drops a High pick back to Any risk", () => {
    expect(effectiveRisk("high", false)).toBe("any")
    expect(effectiveRisk("high", true)).toBe("high")
    expect(effectiveRisk("medium", false)).toBe("medium")
  })

  it("S23: the choice is read back from sc.expert, and is off when nothing is stored", () => {
    expect(EXPERT_KEY).toBe("sc.expert")
    expect(readExpert({ getItem: (k) => (k === "sc.expert" ? "1" : null) })).toBe(true)
    expect(readExpert({ getItem: () => "0" })).toBe(false)
    expect(readExpert({ getItem: () => null })).toBe(false)
    expect(readExpert(null)).toBe(false)
  })

  it("risk reads the backend word, falls back to the costs, and expert always means high", () => {
    const t = all[1]
    expect(riskOf({ ...t, expert: true, risk: "low" })).toBe("high")
    expect(riskOf({ ...t, expert: false, risk: undefined, costs: [] })).toBe("low")
    expect(riskOf({ ...t, expert: false, risk: undefined, costs: ["More heat"] })).toBe("medium")
    expect(riskOf({ ...t, expert: false, risk: "medium", costs: [] })).toBe("medium")
  })

  it("S12: an empty search reads No tweaks match with the text, and names the expert matches that Expert hides", () => {
    expect(emptyState(f({ q: "zzz" }), "Latency", 0)).toEqual({ message: 'No tweaks match "zzz".', extra: null, clear: "search" })
    expect(emptyState(f({ q: "vbs" }), "Gaming", 2)).toEqual({
      message: 'No tweaks match "vbs".',
      extra: "2 expert tweaks match. Turn on Expert tweaks to see them.",
      clear: "search",
    })
    expect(emptyState(f({ q: "vbs" }), "Gaming", 1).extra).toBe("1 expert tweak matches. Turn on Expert tweaks to see it.")
  })

  it("an empty risk pick offers Any risk instead of a search clear", () => {
    expect(emptyState(f({ risk: "medium", tab: "Latency" }), "Latency", 0)).toEqual({ message: "No medium-risk tweaks in Latency.", extra: null, clear: "risk" })
  })
})
