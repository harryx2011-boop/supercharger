// Tweaks library (plan Q66-Q70, Q86, Q88; Contract "Tweaks"): toggles queue changes, the
// review sums them up, one apply sends the batch through one UAC prompt.
export const CATEGORIES = ["Gaming", "Latency", "Power", "Network", "Privacy", "AI/CUDA", "Windows"] as const
export type Category = (typeof CATEGORIES)[number]
export type TweakState = "on" | "off" | "partial" | "unknown"
export type Tweak = {
  id: string
  name: string
  category: Category | string
  what: string
  evidence: "proven" | "unproven"
  risk?: "low" | "medium" | "high"
  source: string
  costs: string[]
  expert: boolean
  needsAdmin: boolean
  needsReboot: boolean
  /** optimizerDuck key this entry ports (joins the sync), when it has one. */
  odKey?: string | null
  state: TweakState
  /** Every action in words (backend `steps`): the card's change line and the steps panel. */
  steps?: Step[]
}
export type Step = { kind: "registry" | "service" | "power" | "plan" | "task"; target: string; name: string; from: string; to: string }
/** Tweak id -> the state it should end in (true = on). Only real changes are kept. */
export type Queue = Map<string, boolean>
export type ApplyReply = { ok: boolean; applied: string[]; failed: { id: string; message: string }[]; restorePoint: boolean | string | null; batchId: string; message?: string }
export type Batch = { batchId: string; t: number | string; on: string[]; off: string[]; restorePoint: boolean | string | null }

/** Queues `wantOn` for the tweak, or drops the entry when that is already its state. */
export function toggle(q: Queue, t: Tweak, wantOn: boolean): Queue {
  const next = new Map(q)
  if ((t.state === "on") === wantOn) next.delete(t.id)
  else next.set(t.id, wantOn)
  return next
}

export function batchOf(q: Queue) {
  const on: string[] = []
  const off: string[] = []
  q.forEach((v, id) => (v ? on : off).push(id))
  return { on, off }
}

export function review(q: Queue, all: Tweak[]) {
  const changes = all.filter((t) => q.has(t.id)).map((tweak) => ({ tweak, to: q.get(tweak.id)! }))
  const costs = [...new Set(changes.filter((c) => c.to).flatMap((c) => c.tweak.costs))]
  const count = (f: (t: Tweak) => boolean) => changes.filter((c) => f(c.tweak)).length
  return { changes, costs, reboot: count((t) => t.needsReboot), expert: count((t) => t.expert), admin: count((t) => t.needsAdmin) }
}

export type TweakFilter = { category: string; q: string; expert: boolean }

/** The rows to show: Expert only when its chip is on; proven first, then by name. */
export function filterTweaks(list: Tweak[], f: TweakFilter) {
  const s = f.q.trim().toLowerCase()
  return list
    .filter((t) => (f.expert || !t.expert) && (f.category === "all" || t.category === f.category))
    .filter((t) => !s || `${t.name} ${t.what} ${t.category}`.toLowerCase().includes(s))
    .sort((a, b) => (a.evidence === b.evidence ? a.name.localeCompare(b.name) : a.evidence === "proven" ? -1 : 1))
}

export function undoQueue(all: Tweak[], id: string, wasOn: boolean): Queue {
  const t = all.find((x) => x.id === id)
  return t ? toggle(new Map(), t, !wasOn) : new Map()
}
export const tweaksInHistory = (batches: Batch[]) => new Set(batches.flatMap((b) => [...b.on, ...b.off])).size
