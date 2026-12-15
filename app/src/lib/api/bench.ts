// Benchmarks (Contract "bench_*"): latency and CPU run in the backend, the WebGPU matmul in the
// window; every result can be recorded so CUDA and before/after show history.
import { call } from "./call"

export type BenchKind = "latency" | "cpu"
export type BenchResult = { kind: string; score: number; unit: string; detail?: string }
export type BenchEntry = { t: number | string; kind: string; score: number; unit: string; label: string }

const wobble = (v: number, by: number) => Math.round(v + (Math.random() - 0.5) * by)

export const benchRun = (kind: BenchKind) =>
  call<BenchResult>("bench_run", { kind }, () =>
    kind === "latency" ? { kind, score: wobble(480, 60), unit: "µs", detail: "Sample" } : { kind, score: wobble(12000, 600), unit: "points", detail: "Sample" },
  )

export const benchRecord = (e: { kind: string; score: number; unit: string; label: string }) => call<{ ok: boolean }>("bench_record", e, () => ({ ok: true }))

export const sampleBenchHistory = (): BenchEntry[] =>
  [182, 176, 190, 201].map((score, i) => ({ t: Date.now() / 1000 - (4 - i) * 86400, kind: "webgpu", score, unit: "GFLOPS", label: i === 3 ? "After tweaks" : "Quick AI benchmark" }))
