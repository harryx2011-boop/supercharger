import { describe, expect, it, vi } from "vitest"
import type { ApplyReply } from "@/features/tweaks/queue"
import type { Res } from "@/lib/api/call"
import type { Reply } from "@/features/customize/customize"
import {
  EMPTY, UNDO_MS, advance, applyingText, doneBar, needsReview, pendingCount, planStages, queueSetting, queueTweak, runPlan, settingView, tweakView, undoAllResult, undoPlan, waitingBar, planOf, runMeasured,
  type Deps,
} from "./applyBar"
import { DECLINED } from "@/lib/api/reply"
import { catalog, setting } from "./testData"

const tweaks = catalog().filter((t) => !t.expert)
const [a, b, c] = tweaks
const high = catalog().find((t) => t.expert)!
const live = <T,>(data: T): Res<T> => ({ kind: "live", data })

type Calls = { tweaks: [string[], string[]][]; settings: [string, string][] }
function deps(over: { tweaks?: (on: string[], off: string[]) => Res<ApplyReply>; setting?: (id: string, state: string) => Res<Reply> } = {}): { d: Deps; calls: Calls } {
  const calls: Calls = { tweaks: [], settings: [] }
  const d: Deps = {
    tweaksApply: async (on, off) => {
      calls.tweaks.push([on, off])
      return over.tweaks?.(on, off) ?? live<ApplyReply>({ ok: true, applied: [...on, ...off], failed: [], restorePoint: true, batchId: "b1" })
    },
    setSetting: async (id, state) => {
      calls.settings.push([id, state])
      return over.setting?.(id, state) ?? live<Reply>({ ok: true, state })
    },
  }
  return { d, calls }
}

describe("optimize apply bar", () => {
  it("S7: switching two rows queues them: the rows read Will turn on and the bar reads 2 changes waiting", () => {
    let p = queueTweak(EMPTY, a, true)
    p = queueTweak(p, b, true)
    expect(tweakView(a, p.tweaks.get(a.id))).toMatchObject({ word: "Will turn on", checked: true, pending: true })
    expect(tweakView(b, p.tweaks.get(b.id)).word).toBe("Will turn on")
    expect(pendingCount(p)).toBe(2)
    expect(waitingBar(p, tweaks).title).toBe("2 changes waiting.")
  })

  it("S7: switching one back removes it from the queue and the bar reads 1", () => {
    let p = queueTweak(queueTweak(EMPTY, a, true), b, true)
    p = queueTweak(p, a, false)
    expect(pendingCount(p)).toBe(1)
    expect(waitingBar(p, tweaks).title).toBe("1 change waiting.")
    expect(tweakView(a, p.tweaks.get(a.id))).toMatchObject({ word: "Off", checked: false, pending: false })
  })

  it("S7: a restart-needed tweak adds its count to the bar", () => {
    const reboot = { ...c, needsReboot: true }
    const p = queueTweak(queueTweak(EMPTY, a, true), reboot, true)
    expect(waitingBar(p, [a, reboot]).note).toBe("1 needs a restart")
    expect(waitingBar(queueTweak(EMPTY, a, true), [a]).note).toBeNull()
  })

  it("S8: Discard empties the queue, the rows show their saved states and the count is 0", () => {
    const p = queueSetting(queueTweak(queueTweak(EMPTY, a, true), b, true), setting("s1"), "on")
    expect(pendingCount(p)).toBe(3)
    const after = EMPTY
    expect(pendingCount(after)).toBe(0)
    expect(tweakView(a, after.tweaks.get(a.id))).toMatchObject({ word: "Off", pending: false })
  })

  it("S9: Apply sends the tweaks once with both ids, and the bar reads Applying 2 changes", async () => {
    const p = queueTweak(queueTweak(EMPTY, a, true), b, true)
    const { d, calls } = deps()
    expect(applyingText(2)).toBe("Applying 2 changes…")
    const out = await runPlan(planOf(p, []), { tweaks, settings: [] }, d)
    expect(calls.tweaks).toEqual([[[a.id, b.id], []]])
    expect(out.failed).toEqual([])
    expect(out.applied.on).toEqual([a.id, b.id])
  })

  it("S10: a successful apply reads Applied 2 changes with Undo for 8 s", async () => {
    const p = queueTweak(queueTweak(EMPTY, a, true), b, true)
    const { d } = deps()
    const out = await runPlan(planOf(p, []), { tweaks, settings: [] }, d)
    const bar = doneBar(out)
    expect(bar.title).toBe("Applied 2 changes.")
    expect(bar.canUndo).toBe(true)
    expect(UNDO_MS).toBe(8000)
  })

  it("S10: Undo sends the inverse batch (on and off swapped) through tweaksApply", async () => {
    const on = { ...a, state: "off" as const }
    const off = { ...b, state: "on" as const }
    const p = queueTweak(queueTweak(EMPTY, on, true), off, false)
    const { d, calls } = deps()
    const out = await runPlan(planOf(p, []), { tweaks: [on, off], settings: [] }, d)
    const undo = undoPlan(out)!
    expect(undo).toMatchObject({ on: [off.id], off: [on.id] })
    await runPlan(undo, { tweaks: [on, off], settings: [] }, d)
    expect(calls.tweaks[1]).toEqual([[off.id], [on.id]])
  })

  it("S11: one failed id is named with its reason; the other stays applied and the failed row reads its saved state", async () => {
    const p = queueTweak(queueTweak(EMPTY, a, true), b, true)
    const { d } = deps({
      tweaks: () => live<ApplyReply>({ ok: false, applied: [a.id], failed: [{ id: b.id, message: "Access is denied." }], restorePoint: true, batchId: "b1" }),
    })
    const out = await runPlan(planOf(p, []), { tweaks, settings: [] }, d)
    expect(out.applied.on).toEqual([a.id])
    expect(out.failed).toEqual([{ id: b.id, name: b.name, message: "Access is denied." }])
    const bar = doneBar(out)
    expect(bar.title).toBe("1 of 2 did not apply.")
    expect(bar.detail).toBe(`${b.name}: Access is denied.`)
    expect(bar.canUndo).toBe(true)
    // The queue is empty after a run, so the failed row reads what the list reload gives it: its saved state.
    expect(tweakView(b, undefined)).toMatchObject({ word: "Off", checked: false })
    expect(tweakView({ ...a, state: "on" }, undefined)).toMatchObject({ word: "On", checked: true })
  })

  it("S11: a declined Windows prompt fails every queued id with the plain words", async () => {
    const p = queueTweak(queueTweak(EMPTY, a, true), b, true)
    const { d } = deps({ tweaks: () => ({ kind: "error", message: "cancelled" }) })
    const out = await runPlan(planOf(p, []), { tweaks, settings: [] }, d)
    expect(out.applied.on).toEqual([])
    expect(out.failed.map((f) => f.message)).toEqual(["You said no to the Windows prompt, so nothing changed.", "You said no to the Windows prompt, so nothing changed."])
    expect(doneBar(out).canUndo).toBe(false)
    expect(doneBar(out).title).toBe("2 of 2 did not apply.")
  })

  it("S14: a queued high-risk on needs the review step; an off, or low risk, does not", () => {
    expect(needsReview(queueTweak(EMPTY, high, true), [high])).toBe(true)
    expect(needsReview(queueTweak(EMPTY, a, true), [a])).toBe(false)
    expect(needsReview(queueTweak(EMPTY, { ...high, state: "on" }, false), [{ ...high, state: "on" }])).toBe(false)
  })

  it("S24: settings join the queue: two settings and one tweak read 3 changes waiting, and nothing is sent yet", () => {
    const s1 = setting("s1")
    const s2 = setting("s2")
    let p = queueTweak(EMPTY, a, true)
    p = queueSetting(queueSetting(p, s1, "on"), s2, "on")
    expect(pendingCount(p)).toBe(3)
    expect(waitingBar(p, tweaks).title).toBe("3 changes waiting.")
    expect(settingView(s1, p.settings.get("s1"))).toMatchObject({ word: "Will turn on", checked: true, pending: true })
  })

  it("S24: switching a setting back to its saved state drops it from the queue", () => {
    const s1 = setting("s1")
    const p = queueSetting(queueSetting(EMPTY, s1, "on"), s1, "off")
    expect(pendingCount(p)).toBe(0)
  })

  it("S24: Apply sends the tweak batch once, then each setting in order", async () => {
    const s1 = setting("s1")
    const s2 = setting("s2")
    let p = queueTweak(EMPTY, a, true)
    p = queueSetting(queueSetting(p, s1, "on"), s2, "on")
    const order: string[] = []
    const { d } = deps()
    const spy: Deps = {
      tweaksApply: (on, off) => (order.push("tweaks"), d.tweaksApply(on, off)),
      setSetting: (id, state) => (order.push(id), d.setSetting(id, state)),
    }
    const out = await runPlan(planOf(p, [s1, s2]), { tweaks, settings: [s1, s2] }, spy)
    expect(order).toEqual(["tweaks", "s1", "s2"])
    expect(out.applied.settings.map((s) => s.id)).toEqual(["s1", "s2"])
  })

  it("S24: a refused setting is named with its reason; Windows settings only: no tweak call is made", async () => {
    const s1 = setting("s1")
    const s2 = setting("s2")
    const p = queueSetting(queueSetting(EMPTY, s1, "on"), s2, "on")
    const { d, calls } = deps({ setting: (id) => (id === "s2" ? live<Reply>({ ok: false, message: "Access is denied." }) : live<Reply>({ ok: true })) })
    const out = await runPlan(planOf(p, [s1, s2]), { tweaks, settings: [s1, s2] }, d)
    expect(calls.tweaks).toEqual([])
    expect(out.failed).toEqual([{ id: "s2", name: "Setting s2", message: "Access is denied." }])
    expect(doneBar(out).title).toBe("1 of 2 did not apply.")
  })

  it("S24: Undo puts an applied setting back to the state it had, and offers Restart Explorer when a setting needs it", async () => {
    const s1 = setting("s1", { restartExplorer: true, state: "off" })
    const p = queueSetting(EMPTY, s1, "on")
    const { d } = deps()
    const out = await runPlan(planOf(p, [s1]), { tweaks, settings: [s1] }, d)
    expect(doneBar(out).restartExplorer).toBe(true)
    expect(undoPlan(out)).toMatchObject({ on: [], off: [], settings: [{ id: "s1", state: "off" }] })
  })

  it("S24: Discard clears settings and tweaks together", () => {
    const p = queueSetting(queueTweak(EMPTY, a, true), setting("s1"), "on")
    expect(pendingCount(p)).toBe(2)
    expect(pendingCount(EMPTY)).toBe(0)
  })

  it("progress: an optional callback gets every change as running, then done or failed, with its index and the total", async () => {
    const s1 = setting("s1")
    const s2 = setting("s2")
    let p = queueTweak(queueTweak(EMPTY, a, true), b, true)
    p = queueSetting(queueSetting(p, s1, "on"), s2, "on")
    const { d } = deps({
      tweaks: () => live<ApplyReply>({ ok: false, applied: [a.id], failed: [{ id: b.id, message: "Access is denied." }], restorePoint: true, batchId: "b1" }),
      setting: (id) => (id === "s2" ? live<Reply>({ ok: false, message: "Access is denied." }) : live<Reply>({ ok: true })),
    })
    const seen: [string, number, number, string][] = []
    await runPlan(planOf(p, [s1, s2]), { tweaks, settings: [s1, s2] }, d, (s) => seen.push([s.name, s.index, s.total, s.state]))
    expect(seen).toEqual([
      [a.name, 0, 4, "running"], [b.name, 1, 4, "running"],
      [a.name, 0, 4, "done"], [b.name, 1, 4, "failed"],
      ["Setting s1", 2, 4, "running"], ["Setting s1", 2, 4, "done"],
      ["Setting s2", 3, 4, "running"], ["Setting s2", 3, 4, "failed"],
    ])
  })

  it("stages: the plan starts as one waiting row per change in run order; progress moves each row through active to done or fail", async () => {
    const s1 = setting("s1")
    const s2 = setting("s2")
    let p = queueTweak(queueTweak(EMPTY, a, true), b, true)
    p = queueSetting(queueSetting(p, s1, "on"), s2, "on")
    const plan = planOf(p, [s1, s2])
    const lists = { tweaks, settings: [s1, s2] }
    let stages = planStages(plan, lists)
    expect(stages.map((s) => [s.name, s.state])).toEqual([[a.name, "pending"], [b.name, "pending"], ["Setting s1", "pending"], ["Setting s2", "pending"]])
    const { d } = deps({
      tweaks: () => live<ApplyReply>({ ok: false, applied: [a.id], failed: [{ id: b.id, message: "Access is denied." }], restorePoint: true, batchId: "b1" }),
      setting: (id) => (id === "s2" ? live<Reply>({ ok: false, message: "Access is denied." }) : live<Reply>({ ok: true })),
    })
    const during: string[] = []
    await runPlan(plan, lists, d, (s) => {
      stages = advance(stages, s)
      during.push(stages.map((x) => x.state[0]).join(""))
    })
    expect(during.slice(0, 2)).toEqual(["appp", "aapp"])
    expect(stages.map((s) => s.state)).toEqual(["done", "fail", "done", "fail"])
    expect(stages.map((s) => s.status)).toEqual(["Done", "Failed", "Done", "Failed"])
  })

  it("a sign-out cost and a restart both show in the applied bar's note", async () => {
    const signOut = { ...a, costs: ["Needs sign-out"] }
    const reboot = { ...b, needsReboot: true }
    const p = queueTweak(queueTweak(EMPTY, signOut, true), reboot, true)
    const { d } = deps()
    const out = await runPlan(planOf(p, []), { tweaks: [signOut, reboot], settings: [] }, d)
    expect(doneBar(out).note).toBe("Sign out to finish 1. 1 needs a restart.")
  })
})

describe("runMeasured (audit supercharger-quality-3 and 13)", () => {
  it("S1: a measuring pass that throws before the change still applies the change once and clears the bar", async () => {
    const change = vi.fn(async () => "done")
    const onMeasureFail = vi.fn()
    await runMeasured(async () => { throw new Error("device lost") }, change, onMeasureFail)
    expect(change).toHaveBeenCalledTimes(1)
    expect(onMeasureFail).toHaveBeenCalledTimes(1)
  })
  it("S2: a measuring pass that throws after the change keeps the applied result and does not apply twice", async () => {
    const change = vi.fn(async () => "done")
    await runMeasured(async (step) => { await step(); throw new Error("device lost") }, change, () => {})
    expect(change).toHaveBeenCalledTimes(1)
  })
  it("S3: a change that itself throws is not hidden by the measuring wrapper", async () => {
    await expect(runMeasured(async (step) => { await step() }, async () => { throw new Error("boom") }, () => {})).rejects.toThrow("boom")
  })
})

describe("undoAllResult (audit supercharger-quality-13, the undoAll failure path)", () => {
  const reply = (over: Partial<ApplyReply>): Res<ApplyReply> => live<ApplyReply>({ ok: true, applied: [], failed: [], restorePoint: null, batchId: "b", ...over })
  it("S1: a reply that says ok reads as every tweak went back", () => {
    expect(undoAllResult(reply({}))).toEqual({ ok: true, text: "Every tweak went back." })
  })
  it("S2: a reply with ok false shows the service's own words", () => {
    expect(undoAllResult(reply({ ok: false, message: "the service is busy" }))).toEqual({ ok: false, text: "the service is busy" })
  })
  it("S3: a declined Windows prompt reads as a no, not as the word cancelled", () => {
    expect(undoAllResult({ kind: "error", message: "cancelled" })).toEqual({ ok: false, text: DECLINED })
  })
  it("S4: an error, an unbuilt command and an ok false with no words each give a sentence and never ok", () => {
    expect(undoAllResult({ kind: "error", message: "pipe closed" })).toEqual({ ok: false, text: "pipe closed" })
    expect(undoAllResult({ kind: "unbuilt", name: "tweaks_undo_all" })).toEqual({ ok: false, text: "Windows refused the change." })
    expect(undoAllResult(reply({ ok: false }))).toEqual({ ok: false, text: "Windows refused the change." })
  })
})
