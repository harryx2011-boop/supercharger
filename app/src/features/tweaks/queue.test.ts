import { describe, expect, it } from "vitest"
import { batchOf, filterTweaks, review, toggle, tweaksInHistory, undoQueue, type Tweak } from "./queue"

const t = (id: string, over: Partial<Tweak> = {}): Tweak => ({
  id, name: id, category: "Gaming", what: "", evidence: "proven", source: "", costs: [], expert: false,
  needsAdmin: true, needsReboot: false, state: "off", ...over,
})

describe("tweak queue", () => {
  const all = [t("a"), t("b", { state: "on" }), t("c", { expert: true, costs: ["Less security"], needsReboot: true })]

  it("S1: queues a change and drops it again when toggled back to the real state", () => {
    let q = toggle(new Map(), all[0], true)
    expect([...q]).toEqual([["a", true]])
    q = toggle(q, all[0], false)
    expect(q.size).toBe(0)
    expect([...toggle(new Map(), all[1], false)]).toEqual([["b", false]])
  })

  it("S2: splits the queue into the on and off lists the apply command takes", () => {
    const q = new Map([["a", true], ["b", false]])
    expect(batchOf(q)).toEqual({ on: ["a"], off: ["b"] })
  })

  it("S3: sums up the review: costs once each, reboot and expert counts", () => {
    const q = new Map([["a", true], ["c", true]])
    const r = review(q, all)
    expect(r.changes.map((c) => c.tweak.id)).toEqual(["a", "c"])
    expect(r.costs).toEqual(["Less security"])
    expect(r).toMatchObject({ reboot: 1, expert: 1, admin: 2 })
  })

  it("S4: filters by category, search, Safe/Expert, and lists proven before unproven", () => {
    const list = [t("x", { evidence: "unproven", name: "Zeta" }), t("y", { name: "Alpha", category: "Network" }), t("z", { expert: true })]
    expect(filterTweaks(list, { category: "all", q: "", expert: false }).map((x) => x.id)).toEqual(["y", "x"])
    expect(filterTweaks(list, { category: "Network", q: "", expert: true }).map((x) => x.id)).toEqual(["y"])
    expect(filterTweaks(list, { category: "all", q: "zet", expert: true }).map((x) => x.id)).toEqual(["x"])
    expect(filterTweaks(list, { category: "all", q: "", expert: true }).map((x) => x.id)).toEqual(["y", "z", "x"])
  })
})

describe("history undo", () => {
  const all = [t("a", { state: "on" }), t("def", { expert: true, costs: ["Less security"], state: "off" })]

  it("I2: an Undo becomes a one-change queue the review gates, Expert counted", () => {
    const q = undoQueue(all, "def", false)
    expect([...q]).toEqual([["def", true]])
    expect(review(q, all)).toMatchObject({ expert: 1, costs: ["Less security"] })
    expect([...undoQueue(all, "a", true)]).toEqual([["a", false]])
    expect(undoQueue(all, "a", false).size).toBe(0)
  })

  it("I2: Undo all says how many tweaks it reverts, each once", () => {
    expect(tweaksInHistory([{ batchId: "1", t: 1, on: ["a", "b"], off: [], restorePoint: null }, { batchId: "2", t: 2, on: [], off: ["a"], restorePoint: null }])).toBe(2)
  })
})
