import { bytes, rate } from "@/lib/format"
import type { AppGroup, Priority, Proc, SortKey } from "@/features/taskmgr/procs"

export type Target = { label: string; pids: Proc[] }
export type MenuAction =
  | { action: "end" | "trim" | "open_location" }
  | { action: "priority"; priority: Priority }
  | { action: "affinity"; affinity: number }

export type ProcRow = AppGroup | Proc
export type ProcColumn = {
  key: SortKey
  label: string
  /** Pixel width of the column; the name column takes the rest. */
  width: number
  cell: (g: ProcRow) => string
  /** 0 to 1 and over: how busy the cell is. */
  load: (g: ProcRow) => number
}

const GB = 1024 ** 3
const pct = (v: number | null) => (v === null ? "—" : `${v.toFixed(1)}%`)
const disk = (g: ProcRow) => ("diskBps" in g ? g.diskBps : g.diskReadBps === null ? null : g.diskReadBps + (g.diskWriteBps ?? 0))
const net = (g: ProcRow) => (g.netRxBps === null ? null : g.netRxBps + (g.netTxBps ?? 0))

export const PROC_COLUMNS: ProcColumn[] = [
  { key: "cpu", label: "CPU", width: 64, cell: (g) => pct(g.cpu), load: (g) => g.cpu / 50 },
  { key: "memBytes", label: "Memory", width: 80, cell: (g) => bytes(g.memBytes), load: (g) => g.memBytes / (4 * GB) },
  { key: "gpuPct", label: "GPU", width: 64, cell: (g) => pct(g.gpuPct), load: (g) => (g.gpuPct ?? 0) / 60 },
  { key: "vramBytes", label: "VRAM", width: 80, cell: (g) => bytes(g.vramBytes), load: (g) => (g.vramBytes ?? 0) / (4 * GB) },
  { key: "diskBps", label: "Disk", width: 88, cell: (g) => rate(disk(g)), load: (g) => (disk(g) ?? 0) / 50e6 },
  { key: "netRxBps", label: "Network", width: 88, cell: (g) => rate(net(g)), load: (g) => (net(g) ?? 0) / 20e6 },
]

/** The grid every process line shares: the name, the six readings, the menu. */
export const PROC_GRID = `minmax(0,1fr) ${PROC_COLUMNS.map((c) => `${c.width}px`).join(" ")} 40px`

/** A reading is "busy" from a quarter of its scale, so only the heavy numbers stand out from the muted rest. */
export const isBusy = (c: ProcColumn, g: ProcRow) => c.load(g) >= 0.25

export const PRIORITIES: { value: Priority; label: string }[] = [
  { value: "high", label: "High" },
  { value: "above_normal", label: "Above normal" },
  { value: "normal", label: "Normal" },
  { value: "below_normal", label: "Below normal" },
  { value: "idle", label: "Low" },
]

/** Which of the five sections an old `focus` id belongs to; null leaves the section as it is. */
export function tabForFocus(focus: string | null): string | null {
  if (!focus) return null
  if (focus.startsWith("app:")) return "running"
  return { startup: "startup", services: "services", tasks: "tasks", apps: "store" }[focus] ?? null
}
