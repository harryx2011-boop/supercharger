// GPU writes through `invoke("apply_gpu", {action})` (spec F9): the app launches the
// elevated CLI behind a Windows UAC prompt and returns what the card reads back.
import { useState, useSyncExternalStore } from "react"
import { invoke, isTauri } from "@tauri-apps/api/core"
import { DECLINED } from "@/lib/api/reply"
import type { CurvePoint } from "./curve-math"

export type FanPoint = { tempC: number; speedPct: number }
export type ApplyAction =
  | { kind: "set_gpu"; powerLimitW?: number; coreOffsetMhz?: number; memOffsetMhz?: number }
  | { kind: "set_fan"; points: FanPoint[] }
  | { kind: "set_curve"; deltas: [number, number][] }
  | { kind: "reset" }
/** What the card reads back after a write; `curve_deltas` counts the points with a non-zero offset. */
type GpuState = { power_limit_w: number; core_offset_mhz: number; mem_offset_mhz: number; fan_auto: boolean; curve_deltas: number }
export type ApplyReply = { ok: true; gpu: GpuState } | { ok: false; message: string }
export type ApplyResult = { ok: boolean; text: string }

/** The edited points whose offset differs from the card's own curve, as [uv, deltaKhz]. */
export function changedDeltas(stock: CurvePoint[], edited: CurvePoint[]): [number, number][] {
  // Point 0 is the anchor the service never writes.
  return edited.flatMap((p, i) => (i > 0 && p.deltaKhz !== stock[i]?.deltaKhz ? [[p.uv, p.deltaKhz] as [number, number]] : []))
}

type GpuEdits = { powerLimitW: number | null; coreOffsetMhz: number | null; memOffsetMhz: number | null }

/** A set_gpu with only the values the user touched (null = untouched), so applying one
 *  never resets the others; null when nothing changed. */
export function gpuAction(e: GpuEdits): ApplyAction | null {
  const picked = Object.fromEntries(Object.entries(e).filter(([, v]) => v !== null))
  return Object.keys(picked).length ? { kind: "set_gpu", ...picked } : null
}

/** A fan curve action; Auto hands the fan back to the driver with no points. */
export function fanAction(points: FanPoint[], auto: boolean): ApplyAction {
  return { kind: "set_fan", points: auto ? [] : [...points].sort((a, b) => a.tempC - b.tempC) }
}

const signed = (v: number) => (v > 0 ? `+${v}` : `${v}`)

export function readApply(r: ApplyReply): ApplyResult {
  if (!r.ok) return { ok: false, text: r.message === "cancelled" ? DECLINED : `Not applied: ${r.message}` }
  const g = r.gpu
  const n = g.curve_deltas
  const curve = n ? ` · ${n} curve point${n > 1 ? "s" : ""} changed` : ""
  return {
    ok: true,
    text: `Applied. Now ${g.power_limit_w} W · core ${signed(g.core_offset_mhz)} MHz · memory ${signed(g.mem_offset_mhz)} MHz · fan ${g.fan_auto ? "automatic" : "on your curve"}${curve}`,
  }
}

// One elevated CLI at a time, app-wide: module state, so it survives tab switches.
let running = false
const listeners = new Set<() => void>()
const setRunning = (v: boolean) => {
  running = v
  listeners.forEach((f) => f())
}
const subscribe = (f: () => void) => (listeners.add(f), () => void listeners.delete(f))

/** Runs `fn` unless another apply is still running, in which case it says so and does nothing. */
export async function exclusive(fn: () => Promise<ApplyResult>): Promise<ApplyResult> {
  if (running) return { ok: false, text: "Another change is still being applied. Wait for it to finish." }
  setRunning(true)
  try {
    return await fn()
  } finally {
    setRunning(false)
  }
}

/** One Apply button's state: every button shows busy while any apply runs, then its own result. */
export function useApply(onApplied?: () => void) {
  const busy = useSyncExternalStore(subscribe, () => running)
  const [result, setResult] = useState<ApplyResult | null>(null)
  const can = isTauri()
  async function apply(action: ApplyAction) {
    const r = await exclusive(async () => {
      try {
        return readApply(await invoke<ApplyReply>("apply_gpu", { action }))
      } catch (e) {
        return { ok: false, text: `Not applied: ${String(e)}` }
      }
    })
    setResult(r)
    if (r.ok) onApplied?.()
  }
  return { can, busy, result, apply }
}
