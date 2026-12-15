// Before / after (plan Q87): the same measurements taken before and after a tweak batch or a
// level change, and the change between them. Benchmarks come from `bench_run` (latency, cpu)
// and the in-window WebGPU matmul; memory and background load from the live snapshot.
export type Measure = {
  latencyUs: number | null
  cpuScore: number | null
  gpuGflops: number | null
  memUsedGb: number | null
  procs: number | null
  cpuPct: number | null
}
export type MeasureKey = keyof Measure
export type Verdict = "better" | "worse" | "same"
export type DeltaRow = { key: MeasureKey; label: string; unit: string; before: number; after: number; pct: number; verdict: Verdict }

/** How each value reads; `lower` = a smaller number is the better result. */
export const MEASURES: { key: MeasureKey; label: string; unit: string; lower: boolean; digits: number }[] = [
  { key: "latencyUs", label: "Timer latency", unit: " µs", lower: true, digits: 0 },
  { key: "cpuScore", label: "CPU score", unit: "", lower: false, digits: 0 },
  { key: "gpuGflops", label: "GPU matmul", unit: " GFLOPS", lower: false, digits: 0 },
  { key: "memUsedGb", label: "Memory in use", unit: " GB", lower: true, digits: 1 },
  { key: "procs", label: "Background processes", unit: "", lower: true, digits: 0 },
  { key: "cpuPct", label: "Idle CPU load", unit: "%", lower: true, digits: 1 },
]

/** Below this, a change is run-to-run noise. */
const NOISE_PCT = 2

export function deltas(before: Measure, after: Measure): DeltaRow[] {
  return MEASURES.flatMap((m) => {
    const b = before[m.key]
    const a = after[m.key]
    if (b === null || a === null || !Number.isFinite(b) || !Number.isFinite(a) || b === 0) return []
    const pct = Math.round(((a - b) / Math.abs(b)) * 1000) / 10
    const verdict: Verdict = Math.abs(pct) < NOISE_PCT ? "same" : pct < 0 === m.lower ? "better" : "worse"
    return [{ key: m.key, label: m.label, unit: m.unit, before: b, after: a, pct, verdict }]
  })
}
