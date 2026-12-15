// 24/7 history from the service (`invoke("history", {range})`): Day = 288 x 5 min,
// Week = 168 x 1 h. A plain browser gets sample buckets, marked as sample (plan Q59).
import { invoke, isTauri } from "@tauri-apps/api/core"

export type Bucket = {
  /** Bucket start, unix seconds. */
  t: number
  ram_used_pct: number | null
  cache_mb: number | null
  cpu_pct: number | null
  gpu_pct: number | null
  gpu_temp_c: number | null
  gpu_w: number | null
  disk_mbps: number | null
  net_mbps: number | null
}
export type MetricKey = Exclude<keyof Bucket, "t">
export type Range = "day" | "week"

/** The metrics Analytics offers, with how each value reads. */
export const METRICS: { key: MetricKey; label: string; unit: string }[] = [
  { key: "ram_used_pct", label: "RAM", unit: "%" },
  { key: "cpu_pct", label: "CPU", unit: "%" },
  { key: "gpu_pct", label: "GPU", unit: "%" },
  { key: "gpu_temp_c", label: "GPU temp", unit: " °C" },
  { key: "disk_mbps", label: "Disk", unit: " MB/s" },
  { key: "net_mbps", label: "Network", unit: " MB/s" },
]

const STEP = { day: 300, week: 3600 }
const LEN = { day: 288, week: 168 }

// Sample only: a working day shape (busy 9-23 h) so the preview shows real structure.
function sample(range: Range): Bucket[] {
  const step = STEP[range]
  const end = Math.floor(Date.now() / 1000 / step) * step
  return Array.from({ length: LEN[range] }, (_, i) => {
    const t = end - (LEN[range] - 1 - i) * step
    const h = new Date(t * 1000).getHours()
    const busy = h >= 9 && h <= 23 ? 1 : 0.25
    const n = Math.sin(t / 5400) * 0.5 + Math.sin(t / 1700) * 0.3
    return {
      t,
      ram_used_pct: 55 + busy * 12 + n * 6,
      cache_mb: 9000 + n * 900,
      cpu_pct: 6 + busy * 22 + n * 9,
      gpu_pct: 3 + busy * busy * 38 + n * 14,
      gpu_temp_c: 42 + busy * 18 + n * 4,
      gpu_w: 30 + busy * 95 + n * 25,
      disk_mbps: 2 + busy * 14 + n * 5,
      net_mbps: 0.4 + busy * 3 + n,
    }
  })
}

export type HistoryResult = { ok: true; source: "live" | "sample"; buckets: Bucket[] } | { ok: false; message: string }

export async function fetchHistory(range: Range): Promise<HistoryResult> {
  if (!isTauri()) return { ok: true, source: "sample", buckets: sample(range) }
  try {
    return { ok: true, source: "live", buckets: await invoke<Bucket[]>("history", { range }) }
  } catch (e) {
    return { ok: false, message: String(e) }
  }
}
