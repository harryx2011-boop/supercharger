// One queue for the whole Optimize place: tweaks and Windows settings wait together, one Apply
// sends the tweak batch once and then each setting, and Undo sends the inverse. Pure: the calls
// come in as `Deps`, so tests run it with fakes. Reuses `queue.ts` (toggle, review) and the
// replies of `api.ts` and `customize.ts`.
import type { Reply, Setting } from "@/features/customize/customize"
import { batchOf, review, toggle, type ApplyReply, type Queue, type Tweak } from "@/features/tweaks/queue"
import type { Res } from "@/lib/api/call"
import type { Stage } from "@/ui/RunStages"
import { failText } from "@/lib/api/reply"
import { riskOf } from "./filter"

export const UNDO_MS = 8000

export type SettingQueue = Map<string, string>
export type Pending = { tweaks: Queue; settings: SettingQueue }
export const EMPTY: Pending = { tweaks: new Map(), settings: new Map() }

export const pendingCount = (p: Pending) => p.tweaks.size + p.settings.size
const plural = (n: number) => `${n} change${n === 1 ? "" : "s"}`

export const queueTweak = (p: Pending, t: Tweak, wantOn: boolean): Pending => ({ ...p, tweaks: toggle(p.tweaks, t, wantOn) })

/** Queues `state` for the setting, or drops the entry when that is what it already holds. */
export function queueSetting(p: Pending, s: Setting, state: string): Pending {
  const settings = new Map(p.settings)
  if (s.state === state) settings.delete(s.id)
  else settings.set(s.id, state)
  return { ...p, settings }
}

/** What a row draws: the switch position, whether it waits, and the word beside it (On, Off, Will turn on ...). */
export type RowView = { checked: boolean; pending: boolean; word: string; locked: boolean }
const TWEAK_WORD = { on: "On", off: "Off", partial: "Partly on", unknown: "Can't read" } as const

export function tweakView(t: Tweak, queued: boolean | undefined): RowView {
  if (queued !== undefined) return { checked: queued, pending: true, word: queued ? "Will turn on" : "Will turn off", locked: false }
  return { checked: t.state === "on", pending: false, word: TWEAK_WORD[t.state], locked: t.state === "unknown" }
}

export function settingView(s: Setting, queued: string | undefined): RowView {
  const locked = !!s.error || s.state === null
  if (queued !== undefined) {
    const word = s.kind === "toggle" ? (queued === "on" ? "Will turn on" : "Will turn off") : "Will change"
    return { checked: queued === "on", pending: true, word, locked }
  }
  if (locked) return { checked: false, pending: false, word: "Can't read", locked }
  return { checked: s.state === "on", pending: false, word: s.kind === "toggle" ? (s.state === "on" ? "On" : "Off") : "", locked }
}

const needsSignOut = (t: Tweak) => t.costs.some((c) => /sign.?out/i.test(c))

/** The bar while changes wait: the count, one sentence, and the restart count when a queued tweak needs one. */
export function waitingBar(p: Pending, tweaks: Tweak[]) {
  const restarts = review(p.tweaks, tweaks).reboot
  return {
    title: `${plural(pendingCount(p))} waiting.`,
    hint: p.tweaks.size > 0 ? "Windows asks once, then all apply." : "Each setting applies in turn.",
    note: restarts > 0 ? `${restarts} needs a restart` : null,
  }
}

export const applyingText = (n: number) => `Applying ${plural(n)}…`

/** An Apply that turns on a high-risk tweak shows the review step first. */
export const needsReview = (p: Pending, tweaks: Tweak[]) => review(p.tweaks, tweaks).changes.some((c) => c.to && riskOf(c.tweak) === "high")

export type SettingChange = { id: string; state: string; prev: string | null }
export type Plan = { on: string[]; off: string[]; settings: SettingChange[] }

export function planOf(p: Pending, settings: Setting[]): Plan {
  const { on, off } = batchOf(p.tweaks)
  return { on, off, settings: [...p.settings].map(([id, state]) => ({ id, state, prev: settings.find((s) => s.id === id)?.state ?? null })) }
}
export const planSize = (plan: Plan) => plan.on.length + plan.off.length + plan.settings.length

export type Failure = { id: string; name: string; message: string }
export type Outcome = {
  applied: Plan
  failed: Failure[]
  total: number
  restarts: number
  signOuts: number
  /** Applied settings that only show after Explorer restarts. */
  explorer: string[]
}

export type Deps = {
  tweaksApply: (on: string[], off: string[]) => Promise<Res<ApplyReply>>
  setSetting: (id: string, state: string) => Promise<Res<Reply>>
}
export type Lists = { tweaks: Tweak[]; settings: Setting[] }
/** One change in a run: its place in the plan (tweaks on, tweaks off, then settings), and where it stands. */
export type StepProgress = { id: string; name: string; index: number; total: number; state: "running" | "done" | "failed" }

const STAGE_OF = { running: ["active", "Applying"], done: ["done", "Done"], failed: ["fail", "Failed"] } as const

/** One waiting row per change, in the order `runPlan` reports them (tweaks on, tweaks off, then settings). */
export function planStages(plan: Plan, lists: Lists): Stage[] {
  const tweak = (id: string) => ({ id, name: lists.tweaks.find((t) => t.id === id)?.name ?? id })
  const setting = (id: string) => ({ id, name: lists.settings.find((s) => s.id === id)?.label ?? id })
  return [...plan.on.map(tweak), ...plan.off.map(tweak), ...plan.settings.map((s) => setting(s.id))].map((s) => ({ ...s, state: "pending" as const, status: "" }))
}

/** The stages after one progress report: that change's row takes its stage and word. */
export const advance = (stages: Stage[], s: StepProgress): Stage[] => stages.map((x) => (x.id === s.id ? { ...x, state: STAGE_OF[s.state][0], status: STAGE_OF[s.state][1] } : x))

const SETTING_REFUSED = "Windows refused the change."

function settingReply(r: Res<Reply>): Reply {
  if (r.kind === "live" || r.kind === "sample") return { ...r.data, message: r.data.ok ? r.data.message : failText(r.data.message, SETTING_REFUSED) }
  return { ok: false, message: r.kind === "error" ? failText(r.message, SETTING_REFUSED) : "Changing settings is not available yet." }
}

/**
 * Sends the tweak batch once, then each setting in order; one failure never stops the rest.
 * `onProgress` (optional) hears each change as "running", then "done" or "failed". The tweak batch is one call,
 * so its changes all start together and finish together.
 */
export async function runPlan(plan: Plan, lists: Lists, deps: Deps, onProgress?: (step: StepProgress) => void): Promise<Outcome> {
  const tweakName = (id: string) => lists.tweaks.find((t) => t.id === id)?.name ?? id
  const failed: Failure[] = []
  const done = new Set<string>()
  const total = planSize(plan)
  const tell = (id: string, name: string, index: number, state: StepProgress["state"]) => onProgress?.({ id, name, index, total, state })

  if (plan.on.length + plan.off.length > 0) {
    const ids = [...plan.on, ...plan.off]
    ids.forEach((id, i) => tell(id, tweakName(id), i, "running"))
    const r = await deps.tweaksApply(plan.on, plan.off)
    const failAll = (message: string) => ids.forEach((id) => failed.push({ id, name: tweakName(id), message }))
    if (r.kind === "unbuilt") failAll("Applying tweaks is not available yet.")
    else if (r.kind === "error") failAll(failText(r.message, SETTING_REFUSED))
    else if (!r.data.ok && r.data.applied.length === 0 && r.data.failed.length === 0) failAll(failText(r.data.message, SETTING_REFUSED))
    else {
      r.data.applied.forEach((id) => done.add(id))
      r.data.failed.forEach((f) => failed.push({ id: f.id, name: tweakName(f.id), message: failText(f.message, SETTING_REFUSED) }))
    }
    ids.forEach((id, i) => tell(id, tweakName(id), i, done.has(id) ? "done" : "failed"))
  }

  const settings: SettingChange[] = []
  for (const [n, s] of plan.settings.entries()) {
    const name = lists.settings.find((x) => x.id === s.id)?.label ?? s.id
    const index = plan.on.length + plan.off.length + n
    tell(s.id, name, index, "running")
    const reply = settingReply(await deps.setSetting(s.id, s.state))
    if (reply.ok) settings.push(s)
    else failed.push({ id: s.id, name, message: reply.message ?? SETTING_REFUSED })
    tell(s.id, name, index, reply.ok ? "done" : "failed")
  }

  const applied: Plan = { on: plan.on.filter((id) => done.has(id)), off: plan.off.filter((id) => done.has(id)), settings }
  const tweaks = lists.tweaks.filter((t) => done.has(t.id))
  return {
    applied,
    failed,
    total: planSize(plan),
    restarts: tweaks.filter((t) => t.needsReboot).length,
    signOuts: tweaks.filter(needsSignOut).length,
    explorer: settings.filter((s) => lists.settings.find((x) => x.id === s.id)?.restartExplorer).map((s) => s.id),
  }
}

/** The inverse of what landed: on and off swapped, each setting back to the state it had. Null when nothing landed. */
export function undoPlan(o: Outcome): Plan | null {
  const plan: Plan = {
    on: o.applied.off,
    off: o.applied.on,
    settings: o.applied.settings.flatMap((s) => (s.prev === null ? [] : [{ id: s.id, state: s.prev, prev: s.state }])),
  }
  return planSize(plan) > 0 ? plan : null
}

/** The bar after a run: what landed, what did not and why, what is left to do, and which buttons make sense. */
export function doneBar(o: Outcome) {
  const landed = planSize(o.applied)
  const note = [o.signOuts > 0 && `Sign out to finish ${o.signOuts}.`, o.restarts > 0 && `${o.restarts} needs a restart.`].filter(Boolean).join(" ")
  return {
    title: o.failed.length > 0 ? `${o.failed.length} of ${o.total} did not apply.` : `Applied ${plural(landed)}.`,
    detail: o.failed.length > 0 ? o.failed.map((f) => `${f.name}: ${f.message}`).join(" ") : null,
    note: note || null,
    canUndo: undoPlan(o) !== null,
    restartExplorer: o.explorer.length > 0,
  }
}

/**
 * Runs `change` inside `measure` (a before/after wrapper). The measuring is optional: when it throws
 * before the change started, the change still runs once; when it throws after, the applied result stays.
 * A throw from the change itself is passed on.
 */
export async function runMeasured<T>(measure: (step: () => Promise<T>) => Promise<unknown>, change: () => Promise<T>, onMeasureFail: () => void) {
  let started = false
  let failure: { error: unknown } | null = null
  const step = async () => {
    started = true
    try {
      return await change()
    } catch (error) {
      failure = { error }
      throw error
    }
  }
  try {
    await measure(step)
  } catch {
    if (failure) throw (failure as { error: unknown }).error
    onMeasureFail()
    if (!started) await step()
  }
}

/** What the "Undo all" call says: the tweaks went back, or the service's own words, or a declined prompt. */
export function undoAllResult(res: Res<ApplyReply>): { ok: boolean; text: string } {
  const ok = (res.kind === "live" || res.kind === "sample") && res.data.ok
  if (ok) return { ok, text: "Every tweak went back." }
  return { ok, text: failText(res.kind === "error" ? res.message : res.kind === "unbuilt" ? undefined : res.data.message, "Windows refused the change.") }
}
