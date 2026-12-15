// The state of the one Apply flow: what waits, what the bar shows, the review step, the 8 s Undo and
// the Explorer restart. The rules are in applyBar.ts; this only holds state and calls them.
import { useCallback, useEffect, useReducer, useState } from "react"
import { exclusive } from "@/features/gpu/apply"
import { idle, reduce, restartExplorer, setSetting, type Setting } from "@/features/customize/customize"
import { tweaksApply, tweaksUndoAll } from "@/features/tweaks/api"
import { undoQueue, type Tweak } from "@/features/tweaks/queue"
import { failText } from "@/lib/api/reply"
import { useBeforeAfter } from "@/lib/use-before-after"
import { latestSnap } from "@/lib/use-live"
import {
  EMPTY, UNDO_MS, advance, doneBar, needsReview, pendingCount, planOf, planSize, planStages, queueSetting, queueTweak, runMeasured, runPlan, undoAllResult, undoPlan,
  type Outcome, type Pending, type Plan,
} from "./applyBar"
import type { BarPhase } from "./OptimizeBar"

type Args = {
  tweaks: Tweak[]
  settings: Setting[]
  /** Reads the tweak list, the history and the settings again. */
  reload: () => Promise<unknown>
  measure: boolean
}

const BUSY = "Another change is still being applied. Wait for it to finish."
const NO_BAR: BarPhase = { kind: "idle" }

export function useApply({ tweaks, settings, reload, measure }: Args) {
  const [pending, setPending] = useState<Pending>(EMPTY)
  const [phase, setPhase] = useState<BarPhase>(NO_BAR)
  const [reviewing, setReviewing] = useState<Pending | null>(null)
  const [note, setNote] = useState<string | null>(null)
  const [ui, dispatch] = useReducer(reduce, idle)
  const [restarting, setRestarting] = useState(false)
  const [explorerFailure, setExplorerFailure] = useState<string>()
  const ba = useBeforeAfter(latestSnap)

  // The applied bar closes by itself once Undo has run out, unless something failed.
  useEffect(() => {
    if (phase.kind !== "done" || !phase.undoable) return
    const id = setTimeout(() => setPhase((p) => (p.kind !== "done" ? p : p.outcome.failed.length > 0 ? { ...p, undoable: false } : NO_BAR)), UNDO_MS)
    return () => clearTimeout(id)
  }, [phase])

  const execute = useCallback(
    async (plan: Plan, measured: boolean) => {
      const lists = { tweaks, settings }
      setPhase({ kind: "applying", count: planSize(plan), stages: planStages(plan, lists) })
      setNote(null)
      const box: { outcome: Outcome | null } = { outcome: null }
      const change = async () => {
        box.outcome = await runPlan(plan, lists, { tweaksApply, setSetting }, (step) =>
          setPhase((p) => (p.kind === "applying" && p.stages ? { ...p, stages: advance(p.stages, step) } : p)),
        )
        return { ok: planSize(box.outcome.applied) > 0, text: doneBar(box.outcome).title }
      }
      const step = () => exclusive(change)
      try {
        if (measured && plan.on.length + plan.off.length > 0) await runMeasured(ba.run, step, ba.clear)
        else await step()
      } catch (e) {
        await reload()
        setPhase(NO_BAR)
        setNote(failText(e instanceof Error ? e.message : undefined, "The change did not finish."))
        return
      }
      await reload()
      const outcome = box.outcome
      if (!outcome) {
        setPhase(NO_BAR)
        setNote(BUSY)
        return
      }
      for (const s of outcome.applied.settings) {
        const setting = settings.find((x) => x.id === s.id)
        if (setting) dispatch({ type: "answer", setting, reply: { ok: true, state: s.state } })
      }
      setPending(EMPTY)
      setPhase({ kind: "done", outcome, undoable: true })
    },
    [tweaks, settings, reload, ba],
  )

  const touch = () => phase.kind === "done" && setPhase(NO_BAR)
  const askApply = (p: Pending, measured: boolean) => {
    if (pendingCount(p) === 0) return
    if (needsReview(p, tweaks)) return setReviewing(p)
    void execute(planOf(p, settings), measured)
  }

  return {
    pending,
    phase,
    note,
    reviewing,
    explorerPending: ui.pending.length,
    restarting,
    explorerFailure,
    beforeAfter: ba,
    busy: phase.kind === "applying",
    switchTweak: (t: Tweak, on: boolean) => (touch(), setPending((p) => queueTweak(p, t, on))),
    switchSetting: (s: Setting, state: string) => (touch(), setPending((p) => queueSetting(p, s, state))),
    discard: () => setPending(EMPTY),
    apply: () => askApply(pending, measure),
    confirmReview: () => {
      const p = reviewing
      setReviewing(null)
      if (p) void execute(planOf(p, settings), measure)
    },
    cancelReview: () => setReviewing(null),
    undo: () => {
      if (phase.kind !== "done") return
      const plan = undoPlan(phase.outcome)
      if (plan) void execute(plan, false)
    },
    undoOne: (id: string, wasOn: boolean) => {
      const q = undoQueue(tweaks, id, wasOn)
      if (q.size === 0) return setNote("That change is already undone.")
      askApply({ tweaks: q, settings: new Map() }, false)
    },
    undoAll: async () => {
      setNote(null)
      const r = await exclusive(async () => {
        return undoAllResult(await tweaksUndoAll())
      })
      await reload()
      setNote(r.text ?? null)
    },
    dismiss: () => setPhase(NO_BAR),
    restartExplorer: async () => {
      setRestarting(true)
      setExplorerFailure(undefined)
      const r = await restartExplorer()
      const ok = (r.kind === "live" || r.kind === "sample") && r.data.ok
      if (ok) dispatch({ type: "restarted" })
      else setExplorerFailure(failText(r.kind === "error" ? r.message : r.kind === "unbuilt" ? "Restarting Explorer is not available yet." : r.data.message, "Windows refused the change."))
      setRestarting(false)
    },
  }
}
