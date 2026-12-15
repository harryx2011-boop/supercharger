// The drive scan that feeds the card and the biggest-folders list. It lives here, not in a
// component: leaving Storage unmounts the place, and a scan that is running (or done) must still
// be there when Harry comes back, so opening the place never starts a second walk of the drive.
import { call } from "@/lib/api/call"
import { scanResult, storageScan, type Progress, type ScanResult } from "./api"

export type ScanState = {
  /** idle: never started; cancelled: stopped by the person, the last result (if any) still stands. */
  phase: "idle" | "scanning" | "done" | "cancelled" | "error"
  /** The latest progress event: the folder being read and, while scanning, the totals so far. */
  progress: Progress | null
  result: ScanResult | null
  message: string | null
}

const IDLE: ScanState = { phase: "idle", progress: null, result: null, message: null }
const states = new Map<string, ScanState>()
const jobs = new Map<string, { jobId: string; stop: () => void }>()
const subs = new Set<() => void>()

function set(mount: string, next: Partial<ScanState>) {
  states.set(mount, { ...(states.get(mount) ?? IDLE), ...next })
  subs.forEach((f) => f())
}

export const scanStore = {
  get: (mount: string): ScanState => states.get(mount) ?? IDLE,
  subscribe(f: () => void) {
    subs.add(f)
    return () => void subs.delete(f)
  },
  /** Starts a scan of `mount`; ignored while one is already running for it. */
  async start(mount: string) {
    if (this.get(mount).phase === "scanning") return
    set(mount, { phase: "scanning", progress: null, message: null })
    const job = await storageScan(`${mount}\\`, async (p) => {
      if (this.get(mount).phase !== "scanning") return
      set(mount, { progress: p })
      if (!p.done) return
      jobs.delete(mount)
      const r = await scanResult(p.jobId, mount)
      if (r.kind === "live" || r.kind === "sample") set(mount, { phase: "done", result: r.data })
      else set(mount, { phase: "error", message: r.kind === "unbuilt" ? "The scan is not available yet." : r.message })
    })
    if (!job.ok) return set(mount, { phase: "error", message: job.res.kind === "unbuilt" ? "The scan is not available yet." : job.res.kind === "error" ? job.res.message : "The scan could not start." })
    jobs.set(mount, { jobId: job.jobId, stop: job.stop })
  },
  /** Stops the running scan on the backend and the event stream; an earlier result stays. */
  async cancel(mount: string) {
    const job = jobs.get(mount)
    if (!job) return
    jobs.delete(mount)
    await call("storage_scan_result", { jobId: job.jobId, cancel: true })
    job.stop()
    set(mount, { phase: "cancelled", message: "Scan cancelled." })
  },
}
