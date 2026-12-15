// Pure shaping for the Analytics tab (spec F10, F11): history buckets into heatmap rows
// and hourly bars, the snapshot into bar data. No React, so the tests run on plain data.
import type { Bucket, MetricKey } from "@/lib/history"
import type { Disk, Proc } from "@/lib/live"

const GB = 1024 ** 3

/** One heatmap cell; `shade` is 0..1, null when there is no value. */
export type Cell = { t: number; value: number | null; shade: number | null }
export type HeatRow = { label: string; cells: Cell[] }

const hourKey = (d: Date) => `${d.getFullYear()}-${d.getMonth()}-${d.getDate()}-${d.getHours()}`

/** Shade = the value's place between the grid's min and max (F10). */
function shadeByRank(rows: HeatRow[]): HeatRow[] {
  const vals = rows.flatMap((r) => r.cells.flatMap((c) => (c.value === null ? [] : [c.value])))
  const lo = Math.min(...vals)
  const hi = Math.max(...vals)
  return rows.map((r) => ({
    ...r,
    cells: r.cells.map((c) => ({ ...c, shade: c.value === null ? null : hi > lo ? (c.value - lo) / (hi - lo) : 0.5 })),
  }))
}

/** Week buckets as 7 day rows (oldest first, today last) x 24 local clock hours. */
export function weekGrid(buckets: Bucket[], key: MetricKey, now = new Date()): HeatRow[] {
  const byHour = new Map(buckets.map((b) => [hourKey(new Date(b.t * 1000)), b[key]]))
  const rows = Array.from({ length: 7 }, (_, r) => {
    const day = new Date(now.getFullYear(), now.getMonth(), now.getDate() - (6 - r))
    const cells = Array.from({ length: 24 }, (_, h) => {
      const at = new Date(day.getFullYear(), day.getMonth(), day.getDate(), h)
      return { t: Math.floor(at.getTime() / 1000), value: byHour.get(hourKey(at)) ?? null, shade: null }
    })
    return { label: r === 6 ? "Today" : day.toLocaleDateString(undefined, { weekday: "short" }), cells }
  })
  return shadeByRank(rows)
}

/** Day buckets (288 x 5 min) averaged per local clock hour, the last 24 hours, oldest first. */
export function dayHours(buckets: Bucket[], key: MetricKey) {
  const hours = new Map<string, { hour: number; vals: number[] }>()
  for (const b of buckets) {
    const at = new Date(b.t * 1000)
    const k = hourKey(at)
    if (!hours.has(k)) hours.set(k, { hour: at.getHours(), vals: [] })
    if (b[key] !== null) hours.get(k)!.vals.push(b[key] as number)
  }
  return [...hours.values()].slice(-24).map(({ hour, vals }) => ({
    hour: `${String(hour).padStart(2, "0")}:00`,
    value: vals.length ? vals.reduce((a, v) => a + v, 0) / vals.length : null,
  }))
}

/** The last minute of per-core samples (oldest first) as one row per core, shaded by load. */
export function coreGrid(samples: number[][]): HeatRow[] {
  const cores = samples.reduce((n, s) => Math.max(n, s.length), 0)
  return Array.from({ length: cores }, (_, c) => ({
    label: `Core ${c}`,
    cells: samples.map((s, t) => {
      const v = s[c] ?? null
      return { t, value: v, shade: v === null ? null : Math.max(0, Math.min(1, v / 100)) }
    }),
  }))
}

/** The apps using the most memory, biggest first, at most `n` (F11). */
export function topApps(procs: Proc[], n = 10) {
  return [...procs]
    .sort((a, b) => b.bytes - a.bytes)
    .slice(0, n)
    .map((p) => ({ name: p.name, gb: p.bytes / GB, cpu: p.cpu }))
}

/** One bar per logical core, in core order (F11). */
export const coreBars = (cores: number[]) => cores.map((pct, i) => ({ core: String(i), pct }))

/** Used and free space per drive, in GB. */
export const diskBars = (disks: Disk[]) =>
  disks.map((d) => ({ drive: d.label ? `${d.mount} ${d.label}` : d.mount, used: (d.totalBytes - d.freeBytes) / GB, free: d.freeBytes / GB }))
