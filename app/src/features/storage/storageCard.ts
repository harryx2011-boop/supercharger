// Rules for the storage card (spec S17, S18, S20): bar layout, the line under the figure, the one action and its preview, what falls when the bar closes up.
import { bytes } from "@/lib/format"
import type { CategoryTotal, Drive, Junk } from "./api"
import type { ClearState } from "./cleanRun"
import { CATEGORIES, categoryById } from "./categories"

export type Segment = { id: string; start: number; cols: number }

export const SUGGEST_MIN_BYTES = 1024 ** 3

export type SuggestionId = "caches" | "recycleBin"
/** `line` states the cost before anything runs; `junk` are the storage_clean ids the action clears. */
export type Suggestion = { action: string; junk: string[]; line: (b: number) => string }

export const SUGGESTIONS: Record<SuggestionId, Suggestion> = {
  caches: {
    action: "Clear caches",
    junk: ["user_temp", "browser_cache", "shader_cache", "thumbnails"],
    line: (b) => `Caches take ${bytes(b)}. Clearing cannot be undone; apps rebuild them.`,
  },
  recycleBin: {
    action: "Empty Recycle Bin",
    junk: ["recycle_bin"],
    line: (b) => `The Recycle Bin holds ${bytes(b)} you already deleted. Emptying cannot be undone.`,
  },
}

/** Every category in the card's order; ids the card does not know are dropped, missing ones are 0. */
export function inOrder(cats: CategoryTotal[]): CategoryTotal[] {
  const got = new Map(cats.map((c) => [c.id, c.bytes]))
  return CATEGORIES.map((k) => ({ id: k.id, bytes: got.get(k.id) ?? 0 }))
}

/** Columns per category on a bar of `columns` that stands for `capacity` bytes. The used columns
 *  are the rounded share of the sum; largest remainders fill the rounding gap, and every category
 *  with bytes keeps at least one column. */
export function layoutBar(cats: CategoryTotal[], capacity: number, columns: number): Segment[] {
  const live = cats.filter((c) => c.bytes > 0)
  const sum = live.reduce((a, c) => a + c.bytes, 0)
  if (!live.length || capacity <= 0 || columns <= 0) return []
  const scale = columns / Math.max(capacity, sum)
  const target = Math.min(columns, Math.max(live.length, Math.round(sum * scale)))
  const ideal = live.map((c) => (c.bytes / sum) * target)
  const cols = ideal.map((v) => Math.max(1, Math.floor(v)))
  let gap = target - cols.reduce((a, n) => a + n, 0)
  const byRemainder = ideal.map((v, i) => ({ i, r: v - Math.floor(v) })).sort((a, b) => b.r - a.r)
  for (let k = 0; gap > 0; k = (k + 1) % byRemainder.length, gap--) cols[byRemainder[k].i]++
  while (gap < 0) {
    const big = cols.indexOf(Math.max(...cols))
    if (cols[big] <= 1) break
    cols[big]--
    gap++
  }
  let start = 0
  return live.map((c, i) => {
    const seg = { id: c.id, start, cols: cols[i] }
    start += cols[i]
    return seg
  })
}

/** The one line shown above the bar while a category is hovered or focused. */
export function factFor(id: string, b: number, of: number): string {
  const blurb = categoryById.get(id)?.blurb ?? ""
  if (b <= 0) return `None found · ${blurb}`
  const pct = of > 0 ? (b / of) * 100 : 0
  return `${pct < 1 ? "Under 1%" : `${Math.round(pct)}%`} · ${blurb}`
}

/** Caches or the Recycle Bin, whichever frees more, when it frees at least SUGGEST_MIN_BYTES. */
export function pickSuggestion(cats: CategoryTotal[]): CategoryTotal | null {
  const options = cats.filter((c) => c.id in SUGGESTIONS && c.bytes >= SUGGEST_MIN_BYTES)
  return options.sort((a, b) => b.bytes - a.bytes)[0] ?? null
}

/** Categories after a clean freed some bytes, never below zero. */
export function applyFreed(cats: CategoryTotal[], freed: Record<string, number>): CategoryTotal[] {
  return cats.map((c) => ({ id: c.id, bytes: Math.max(0, c.bytes - (freed[c.id] ?? 0)) }))
}

const ORDINAL = ["", "", "2nd", "3rd"]

/** What the numbers say about one category: its rank by size and its share of what is used. */
export function findingFor(id: string, cats: CategoryTotal[]): string {
  const mine = cats.find((c) => c.id === id)?.bytes ?? 0
  if (mine <= 0) return "None found on this drive."
  const used = cats.reduce((a, c) => a + c.bytes, 0)
  const rank = cats.filter((c) => c.bytes > mine).length + 1
  const pct = (mine / used) * 100
  const place = rank === 1 ? "Largest" : `${ORDINAL[rank] || `${rank}th`} largest`
  return `${place}, ${pct < 1 ? "under 1%" : `${Math.round(pct)}%`} of what is used.`
}

/** The rest-state line: free space, with the word first when the drive is 90% full or more. */
export const ALMOST_FULL = "Almost full."

export function driveStatus(d: Drive): string {
  const free = `${bytes(d.freeBytes)} free on ${d.mount}`
  return d.totalBytes > 0 && (d.totalBytes - d.freeBytes) / d.totalBytes >= 0.9 ? `${ALMOST_FULL} ${free}` : free
}

/** The junk items one action clears, the biggest first: the rows of the preview list. */
export const previewItems = (id: SuggestionId, junk: Junk[]): Junk[] =>
  junk.filter((j) => SUGGESTIONS[id].junk.includes(j.id)).sort((a, b) => b.bytes - a.bytes)

export const previewTotal = (items: Junk[], ticked: Set<string>) => items.filter((j) => ticked.has(j.id)).reduce((a, j) => a + j.bytes, 0)

export type Fall = { id: string; from: number; cols: number }

/** The columns that left the bar between two layouts, so they can fall. A category that shrank loses its end columns.
 *  Under reduced motion nothing falls and the segment just shrinks. */
export function closeUp(prev: Segment[], next: Segment[], reduced: boolean): Fall[] {
  if (reduced) return []
  const now = new Map(next.map((s) => [s.id, s.cols]))
  return prev.flatMap((s) => {
    const kept = now.get(s.id) ?? 0
    return kept < s.cols ? [{ id: s.id, from: s.start + kept, cols: s.cols - kept }] : []
  })
}

/** Which motions run: all of them, or none when the person asked for reduced motion. */
export const motionPlan = (reduced: boolean) => ({ slide: !reduced, fall: !reduced, countUp: !reduced })

/** Without a per-category scan the card shows what the overview knows (caches, Recycle Bin) and the rest as Other. */
export function fallbackCategories(d: Drive, junk: Junk[]): CategoryTotal[] {
  const used = Math.max(0, d.totalBytes - d.freeBytes)
  const caches = Math.min(used, junk.filter((j) => SUGGESTIONS.caches.junk.includes(j.id)).reduce((a, j) => a + j.bytes, 0))
  const bin = Math.min(used - caches, junk.find((j) => j.id === "recycle_bin")?.bytes ?? 0)
  return [{ id: "caches", bytes: caches }, { id: "recycleBin", bytes: bin }, { id: "other", bytes: used - caches - bin }]
}

const GIB = 1024 ** 3
const TIB = 1024 ** 4
const unitOf = (total: number) => (total >= 2 * TIB ? "TB" : "GB")

/** The big figure's number and unit, fixed per drive so a count-up never changes unit half way. */
export function figureOf(b: number, total: number): { value: number; unit: "GB" | "TB"; text: string } {
  const unit = unitOf(total)
  const value = Math.max(0, b) / (unit === "TB" ? TIB : GIB)
  return { value, unit, text: `${value.toFixed(1)} ${unit}` }
}

/** "of 1000 GB used", the drive's size in the same unit as the figure. */
export const totalText = (total: number) => `of ${Math.round(total / (unitOf(total) === "TB" ? TIB : GIB))} ${unitOf(total)} used`

export type StatusView =
  | { kind: "rest"; text: string }
  | { kind: "hover"; id: string; bytes: number; finding: string }
  | { kind: "scanning"; path: string }
  | { kind: "emptying"; name: string; index: number; of: number }
  | { kind: "done"; text: string }
  | { kind: "failed"; text: string }

type StatusInput = { drive: Drive; cats: CategoryTotal[]; scanning: boolean; path: string; scanError: string | null; clear: ClearState; active: string | null }

/** The one line under the figure. A run in progress or its failure wins, then the scan, then a hovered category, then the last result, then free space. */
export function statusView({ drive, cats, scanning, path, scanError, clear, active }: StatusInput): StatusView {
  if (clear.step === "emptying") return { kind: "emptying", name: clear.item.name, index: clear.index, of: clear.of }
  if (clear.step === "failed") return { kind: "failed", text: clear.message }
  if (scanError) return { kind: "failed", text: `Could not scan ${drive.mount}. ${scanError}` }
  if (scanning) return { kind: "scanning", path }
  if (active) return { kind: "hover", id: active, bytes: cats.find((c) => c.id === active)?.bytes ?? 0, finding: findingFor(active, cats) }
  if (clear.step === "done") return { kind: "done", text: `Freed ${bytes(clear.freed)}.` }
  return { kind: "rest", text: driveStatus(drive) }
}
