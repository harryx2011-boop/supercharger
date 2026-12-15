import type { Culprit } from "@/features/dashboard/culprits"
import type { LevelId } from "@/features/dashboard/levels"
import { LEVEL_NAME } from "@/features/dashboard/profiles"
import type { Snapshot } from "@/lib/live"
import { bytes, duration, num, rate } from "@/lib/format"

/** The old tab ids that open a part of this place further down; the place scrolls to it. */
export function scrollTarget(section?: string): string | null {
  return section === "analytics" ? "history" : null
}

export const LEVEL_OPTIONS = (Object.keys(LEVEL_NAME) as LevelId[]).map((id) => ({ id, label: LEVEL_NAME[id] }))

/** What each level sets, one plain line. */
export const PLAN: Record<LevelId, string> = {
  quiet: "Balanced plan, GPU at 80 %",
  balanced: "Balanced plan, stock GPU",
  max: "Ultimate plan, stock GPU",
  surge: "Ultimate plan, max GPU limit, Optimize",
}

export type HealthLevel = "good" | "warn" | "bad"
export type HealthFix = { kind: "optimize" | "tab" | "tweaks" | "clean"; target?: string }
export type HealthItem = { id: string; level: HealthLevel; title: string; detail: string; fix?: HealthFix }

/** A status is a word first; the colour only repeats it. */
export const HEALTH_WORD: Record<HealthLevel, string> = { good: "Healthy", warn: "Needs a look", bad: "Needs a fix" }
export const HEALTH_FIX_LABEL: Record<HealthFix["kind"], string> = { optimize: "Optimize", tab: "Open", tweaks: "See tweaks", clean: "Clean up" }
const ORDER: Record<HealthLevel, number> = { bad: 0, warn: 1, good: 2 }

/** Worst first, the original order kept inside a level. */
export const sortHealth = (items: HealthItem[]) => [...items].sort((a, b) => ORDER[a.level] - ORDER[b.level])

/** The one line under a culprit's name: how many processes, whether it keeps growing, then the reasons. */
export function culpritSentence(c: Culprit): string {
  return [c.pids.length > 1 ? `${c.pids.length} processes` : null, c.growing ? "Growing" : null, ...c.reasons].filter(Boolean).join(" · ")
}

export const CULPRIT_COLUMNS = [
  { label: "CPU", width: 56, cell: (c: Culprit) => `${Math.round(c.cpu)}%` },
  { label: "RAM", width: 72, cell: (c: Culprit) => bytes(c.memBytes) },
  { label: "Disk", width: 88, cell: (c: Culprit) => rate(c.diskBps) },
  { label: "GPU", width: 56, cell: (c: Culprit) => `${Math.round(c.gpuPct)}%` },
  { label: "VRAM", width: 72, cell: (c: Culprit) => bytes(c.vramBytes) },
]

export type Reading = { label: string; value: string }

/** The ten live numbers the old Analytics and Dashboard strips showed, now as plain label and value pairs. */
export function readings(snap: Snapshot): Reading[] {
  const g = snap.gpu
  return [
    { label: "Uptime", value: duration(snap.uptimeS) },
    { label: "Processes", value: num(snap.procCount) },
    { label: "CPU clock", value: snap.cpuMhz === null ? "—" : `${(snap.cpuMhz / 1000).toFixed(2)} GHz` },
    { label: "Disk read", value: rate(snap.diskReadBps) },
    { label: "Disk write", value: rate(snap.diskWriteBps) },
    { label: "Download", value: rate(snap.netRxBps) },
    { label: "Upload", value: rate(snap.netTxBps) },
    { label: "GPU core", value: num(g?.coreMhz ?? null, " MHz") },
    { label: "GPU memory", value: num(g?.memMhz ?? null, " MHz") },
    { label: "Fan", value: num(g?.fanPct ?? null, "%") },
  ]
}
