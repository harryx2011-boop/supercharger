// Runs a change between two measurements (plan Q87): benchmarks + memory/background snapshot
// before, the change, a short settle, the same again after. State lives in the caller's screen.
import { useState, type Dispatch, type SetStateAction } from "react"
import { benchRun } from "./api/bench"
import type { Measure } from "./before-after"
import { split, type Snapshot } from "./live"
import { webgpuMatmul } from "./webgpu-bench"

export type BAPhase = "idle" | "before" | "change" | "settle" | "after" | "done"
export type BAState = { phase: BAPhase; before: Measure | null; after: Measure | null; sample: boolean; note: string | null }

const SETTLE_MS = 3000

async function measure(snap: () => Snapshot | null): Promise<{ m: Measure; sample: boolean }> {
  const lat = await benchRun("latency")
  const cpu = await benchRun("cpu")
  const gpu = await webgpuMatmul()
  const s = snap()
  const score = (r: typeof lat) => (r.kind === "live" || r.kind === "sample" ? r.data.score : null)
  const mem = s ? split(s) : null
  return {
    sample: lat.kind === "sample" || s?.source === "sample",
    m: {
      latencyUs: score(lat),
      cpuScore: score(cpu),
      gpuGflops: gpu.ok ? gpu.gflops : null,
      memUsedGb: mem ? mem.appsGb : null,
      procs: s?.procCount ?? null,
      cpuPct: s ? s.cpu : null,
    },
  }
}

const IDLE: BAState = { phase: "idle", before: null, after: null, sample: false, note: null }

type Change = () => Promise<{ ok: boolean; text?: string }>
type Measured = () => Promise<{ m: Measure; sample: boolean }>

export async function runBeforeAfter(measureOnce: Measured, change: Change, setState: Dispatch<SetStateAction<BAState>>, settleMs = SETTLE_MS) {
  setState({ ...IDLE, phase: "before" })
  const before = await measureOnce()
  setState((s) => ({ ...s, phase: "change", before: before.m, sample: before.sample }))
  const r = await change()
  if (!r.ok) return (setState((s) => ({ ...s, phase: "done", note: r.text ?? null })), r)
  setState((s) => ({ ...s, phase: "settle" }))
  await new Promise((f) => setTimeout(f, settleMs))
  setState((s) => ({ ...s, phase: "after" }))
  const after = await measureOnce()
  setState((s) => ({ ...s, phase: "done", after: after.m, sample: s.sample || after.sample, note: r.text ?? null }))
  return r
}

/** `run(change)` measures, runs the change, measures again. A failed change stops before "after" and shows its reason. */
export function useBeforeAfter(snap: () => Snapshot | null) {
  const [state, setState] = useState<BAState>(IDLE)
  const run = (change: Change) => runBeforeAfter(() => measure(snap), change, setState)
  return { state, run, clear: () => setState(IDLE) }
}
