import { useSyncExternalStore } from "react"
import { hasData } from "@/lib/api/call"
import { stopStress } from "./tools"

export type GpuJob = { id: string; kind: "stress" | "tune"; unlisten: () => void }

let job: GpuJob | null = null
const listeners = new Set<() => void>()
const set = (j: GpuJob | null) => {
  job = j
  listeners.forEach((f) => f())
}
const subscribe = (f: () => void) => (listeners.add(f), () => void listeners.delete(f))

export const currentGpuJob = () => job
export const trackGpuJob = (j: GpuJob) => set(j)
export const endGpuJob = (id: string) => job?.id === id && set(null)

export async function stopGpuJob() {
  const j = job
  if (!j) return false
  const r = await stopStress(j.id)
  j.unlisten()
  if (job === j) set(null)
  return hasData(r) && r.data.ok
}

export const useGpuJob = () => useSyncExternalStore(subscribe, currentGpuJob)
