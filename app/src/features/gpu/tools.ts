// GPU tools (Contract "Dial + GPU tools"): what is applied to the card now, the 10-minute
// stress test and auto-tune (both stream events), and the performance level. Samples only in
// a browser, always marked.
import { call, runJob } from "@/lib/api/call"
import type { LevelId } from "@/features/dashboard/levels"

export type Applied = { powerLimitW: number; stockLimitW: number; coreOffsetMhz: number; memOffsetMhz: number; fanAuto: boolean; curveDeltas: number }
export type StressEvent = { jobId: string; elapsedS: number; util: number; tempC: number; clockMhz: number; watts: number; errors: number; done?: boolean; stable?: boolean }
export type TuneEvent = { jobId: string; step: number; offsetMhz: number; stable: boolean; done?: boolean; bestOffsetMhz?: number; message?: string }
export type LevelReply = { ok: boolean; message?: string; level: LevelId; appliedAt: number | string; powerPlan: string; gpuLimitW: number | null }
export type LevelNow = { level: LevelId | null; appliedAt: number | string | null; powerPlan: string }

const signed = (v: number) => (v > 0 ? `+${v}` : `${v}`)

/** The banner's words: every way the card differs from stock, or `stock: true`. */
export function appliedSummary(a: Applied) {
  const parts: string[] = []
  if (a.powerLimitW !== a.stockLimitW) parts.push(`Power ${a.powerLimitW} W (stock ${a.stockLimitW} W)`)
  if (a.coreOffsetMhz) parts.push(`Core ${signed(a.coreOffsetMhz)} MHz`)
  if (a.memOffsetMhz) parts.push(`Memory ${signed(a.memOffsetMhz)} MHz`)
  if (!a.fanAuto) parts.push("Fan on your curve")
  if (a.curveDeltas) parts.push(`${a.curveDeltas} curve point${a.curveDeltas === 1 ? "" : "s"} changed`)
  return { stock: parts.length === 0, parts }
}

export const sampleApplied = (): Applied => ({ powerLimitW: 230, stockLimitW: 215, coreOffsetMhz: 90, memOffsetMhz: 0, fanAuto: true, curveDeltas: 0 })

// Sample streams: compressed in time (one frame stands for many seconds).
const stressFrames = (minutes: number) => (jobId: string): StressEvent[] =>
  Array.from({ length: 40 }, (_, i) => ({
    jobId, elapsedS: Math.round(((i + 1) / 40) * minutes * 60), util: 97 + Math.sin(i) * 2, tempC: Math.min(74, 48 + i * 1.4),
    clockMhz: 1890 - Math.min(60, i * 3), watts: 205 + Math.sin(i / 2) * 8, errors: 0, done: i === 39, stable: i === 39 ? true : undefined,
  }))
const tuneFrames = (stepMhz: number, maxMhz: number) => (jobId: string): TuneEvent[] => {
  const steps = Math.floor(maxMhz / stepMhz)
  const failAt = Math.min(steps, 7)
  return Array.from({ length: failAt }, (_, i) => {
    const offsetMhz = (i + 1) * stepMhz
    const last = i === failAt - 1
    return { jobId, step: i + 1, offsetMhz, stable: !last, done: last, bestOffsetMhz: last ? offsetMhz - stepMhz : undefined, message: last ? "Sample: found the edge one step back." : undefined }
  })
}

export const startStress = (minutes: number, on: (e: StressEvent) => void) => runJob<StressEvent>("gpu_stress", { minutes }, "gpu-stress", on, stressFrames(minutes), 400)
export const stopStress = (jobId: string) => call<{ ok: boolean }>("gpu_stress_stop", { jobId }, () => ({ ok: true }))
export const startTune = (p: { stepMhz: number; maxMhz: number; secondsPerStep: number }, on: (e: TuneEvent) => void) =>
  runJob<TuneEvent>("gpu_autotune", p, "gpu-autotune", on, tuneFrames(p.stepMhz, p.maxMhz), 700)

let sampleLevel: LevelNow = { level: null, appliedAt: null, powerPlan: "Balanced" }
export const levelCurrent = () => call<LevelNow>("level_current", {}, () => sampleLevel)
export const levelApply = (level: LevelId) =>
  call<LevelReply>("level_apply", { level }, () => {
    const plan = level === "max" || level === "surge" ? "Ultimate Performance" : "Balanced"
    sampleLevel = { level, appliedAt: Date.now() / 1000, powerPlan: plan }
    return { ok: true, level, appliedAt: sampleLevel.appliedAt!, powerPlan: plan, gpuLimitW: null, message: "Sample: nothing changed on your PC." }
  })
