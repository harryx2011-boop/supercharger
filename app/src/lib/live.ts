// Live PC snapshot: the Tauri `snapshot` command in the app window, sample data in a
// plain browser (plan Q59: sample data is always marked as sample).
import { invoke, isTauri } from "@tauri-apps/api/core"

/** `cpu` is % of the whole machine; null from an older backend. */
export type Proc = { name: string; bytes: number; cpu: number | null }
export type Disk = { mount: string; label: string; totalBytes: number; freeBytes: number }
export type Gpu = {
  name: string
  util: number
  tempC: number
  watts: number
  vramUsed: number
  vramTotal: number
  /** Watts; 0 when the driver does not report them. */
  limitMinW: number
  limitMaxW: number
  limitDefaultW: number
  fans: number
  /** The power limit in force now, watts. */
  limitW: number | null
  /** Fan 0 on the driver's automatic curve. */
  fanAuto: boolean | null
  coreMhz: number | null
  memMhz: number | null
  fanPct: number | null
}
export type Snapshot = {
  source: "live" | "sample"
  totalBytes: number
  freeBytes: number
  cacheBytes: number
  cpu: number
  gpu: Gpu | null
  procs: Proc[]
  /** One value per logical core, 0-100. */
  cpuCores: number[]
  cpuMhz: number | null
  uptimeS: number | null
  procCount: number | null
  disks: Disk[]
  diskReadBps: number | null
  diskWriteBps: number | null
  netRxBps: number | null
  netTxBps: number | null
}

type Wire = Omit<Snapshot, "source" | "gpu" | "procs" | keyof Extra> &
  Partial<Extra> & { gpu: (Omit<Gpu, keyof GpuExtra> & Partial<GpuExtra>) | null; procs: { name: string; bytes: number; cpu?: number }[] }
type Extra = Pick<Snapshot, "cpuCores" | "cpuMhz" | "uptimeS" | "procCount" | "disks" | "diskReadBps" | "diskWriteBps" | "netRxBps" | "netTxBps">
type GpuExtra = Pick<Gpu, "coreMhz" | "memMhz" | "fanPct" | "limitW" | "fanAuto">

/** The backend's reply with every newer field present: lists empty, numbers null when missing. */
export function normalize(w: Wire, source: Snapshot["source"] = "live"): Snapshot {
  const n = (v: number | null | undefined) => (typeof v === "number" && Number.isFinite(v) ? v : null)
  return {
    ...w,
    source,
    gpu: w.gpu && {
      ...w.gpu,
      coreMhz: n(w.gpu.coreMhz),
      memMhz: n(w.gpu.memMhz),
      fanPct: n(w.gpu.fanPct),
      limitW: n(w.gpu.limitW),
      fanAuto: typeof w.gpu.fanAuto === "boolean" ? w.gpu.fanAuto : null,
    },
    procs: w.procs.map((p) => ({ name: p.name, bytes: p.bytes, cpu: n(p.cpu) })),
    cpuCores: w.cpuCores ?? [],
    cpuMhz: n(w.cpuMhz),
    uptimeS: n(w.uptimeS),
    procCount: n(w.procCount),
    disks: w.disks ?? [],
    diskReadBps: n(w.diskReadBps),
    diskWriteBps: n(w.diskWriteBps),
    netRxBps: n(w.netRxBps),
    netTxBps: n(w.netTxBps),
  }
}

const GB = 1024 ** 3

export function split(s: Pick<Snapshot, "totalBytes" | "freeBytes" | "cacheBytes">) {
  const totalGb = s.totalBytes / GB
  const freeGb = Math.min(totalGb, s.freeBytes / GB)
  const cacheGb = Math.min(totalGb - freeGb, s.cacheBytes / GB)
  return { appsGb: Math.max(0, totalGb - freeGb - cacheGb), cacheGb, freeGb, totalGb }
}

let tick = 0
const wave = (base: number, by: number) => base + Math.sin(tick / 3 + base) * by

const CORES = 16

function sample(): Snapshot {
  tick++
  const cpuCores = Array.from({ length: CORES }, (_, i) => Math.max(1, Math.min(100, wave(i % 4 === 0 ? 38 : 14, i % 3 === 0 ? 22 : 9) + Math.sin(tick / 2 + i) * 6)))
  return {
    source: "sample",
    totalBytes: 32 * GB,
    freeBytes: wave(8.8, 0.4) * GB,
    cacheBytes: wave(9.8, 0.3) * GB,
    cpu: cpuCores.reduce((a, v) => a + v, 0) / CORES,
    gpu: {
      name: "Sample GPU", util: wave(40, 20), tempC: wave(61, 3), watts: wave(128, 25), vramUsed: wave(5.1, 0.3) * GB, vramTotal: 8 * GB,
      limitMinW: 125, limitMaxW: 240, limitDefaultW: 215, fans: 1, limitW: 215, fanAuto: true, coreMhz: wave(1845, 60), memMhz: 7000, fanPct: wave(46, 6),
    },
    procs: [
      { name: "Ollama", bytes: 4.2 * GB, cpu: wave(9, 5) },
      { name: "Roblox", bytes: 2.1 * GB, cpu: wave(14, 4) },
      { name: "Code", bytes: 1.6 * GB, cpu: wave(3, 2) },
      { name: "Firefox", bytes: 1.4 * GB, cpu: wave(4, 2) },
      { name: "Discord", bytes: 1.1 * GB, cpu: wave(1.5, 1) },
      { name: "Steam", bytes: 0.9 * GB, cpu: 0.6 },
      { name: "Explorer", bytes: 0.7 * GB, cpu: 0.4 },
      { name: "Spotify", bytes: 0.6 * GB, cpu: wave(1, 0.5) },
      { name: "OBS", bytes: 0.5 * GB, cpu: wave(2, 1) },
      { name: "Terminal", bytes: 0.3 * GB, cpu: 0.2 },
      { name: "Search", bytes: 0.2 * GB, cpu: 0.1 },
      { name: "Widgets", bytes: 0.1 * GB, cpu: 0 },
    ],
    cpuCores,
    cpuMhz: wave(4200, 300),
    uptimeS: 3 * 86400 + 5 * 3600 + tick,
    procCount: 312,
    disks: [
      { mount: "C:", label: "Windows", totalBytes: 1000 * GB, freeBytes: 412 * GB },
      { mount: "D:", label: "Projects", totalBytes: 2000 * GB, freeBytes: 1300 * GB },
    ],
    diskReadBps: Math.max(0, wave(12, 10)) * 1e6,
    diskWriteBps: Math.max(0, wave(4, 3)) * 1e6,
    netRxBps: Math.max(0, wave(2.4, 2)) * 1e6,
    netTxBps: Math.max(0, wave(0.4, 0.3)) * 1e6,
  }
}

export async function fetchSnapshot(): Promise<Snapshot> {
  if (!isTauri()) return sample()
  return normalize(await invoke<Wire>("snapshot"))
}

/** The service's tagged reply (crates/core protocol.rs `Response`). */
export type ServiceReply =
  | { reply: "optimized"; report: { freed_mb: number } }
  | { reply: "cooldown"; retry_after_s: number }
  | { reply: "error"; code: string }
  | { reply: "pong" }

export type OptimizeResult = { ok: true; freedMb: number } | { ok: false; message: string }

export function readReply(r: ServiceReply): OptimizeResult {
  switch (r.reply) {
    case "optimized":
      return { ok: true, freedMb: r.report.freed_mb }
    case "cooldown":
      return { ok: false, message: `Cooling down, try again in ${r.retry_after_s} s` }
    case "error":
      return { ok: false, message: `The service refused: ${r.code}` }
    default:
      return { ok: false, message: "Unexpected reply from the service" }
  }
}

/** What Optimize reports; freed_mb is after minus before, so it can be zero or negative. */
export function freedLabel(mb: number) {
  if (mb <= 0) return "Nothing to free right now"
  return mb >= 1024 ? `Freed ${(mb / 1024).toFixed(1)} GB` : `Freed ${Math.round(mb)} MB`
}
