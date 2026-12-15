// Polls the snapshot once a second and keeps 60 s of history for the charts.
// Optimize goes to the elevated service in the app window; in a browser it only
// redraws sample data, marked as sample (plan Q59). Logic: live.ts (spec S6, S7, S12).
import { useEffect, useState } from "react"
import { invoke, isTauri } from "@tauri-apps/api/core"
import { appHidden } from "./visibility"
import { fetchSnapshot, readReply, split, type OptimizeResult, type ServiceReply, type Snapshot } from "./live"

const LEN = 60
/** GPU sensor graphs keep 10 minutes (plan Q92). */
const SENSOR_LEN = 600
const push = (a: number[], v: number, len = LEN) => [...a.slice(-(len - 1)), v]

export type History = { cpu: number[]; gpu: number[]; ram: number[]; vram: number[]; cores: number[][] }
export type Sensors = { clock: number[]; temp: number[]; power: number[]; fan: number[]; vram: number[] }

// The latest snapshot for code outside React (before/after measurements).
let latest: Snapshot | null = null
export const latestSnap = () => latest

export function useLive() {
  const [snap, setSnap] = useState<Snapshot | null>(null)
  const [hist, setHist] = useState<History>({ cpu: [], gpu: [], ram: [], vram: [], cores: [] })
  const [sensors, setSensors] = useState<Sensors>({ clock: [], temp: [], power: [], fan: [], vram: [] })
  const [error, setError] = useState<string | null>(null)

  useEffect(() => {
    let alive = true
    const run = async () => {
      try {
        const s = await fetchSnapshot()
        if (!alive) return
        latest = s
        setSnap(s)
        setError(null)
        const g = s.gpu
        if (g)
          setSensors((h) => ({
            clock: push(h.clock, g.coreMhz ?? NaN, SENSOR_LEN),
            temp: push(h.temp, g.tempC, SENSOR_LEN),
            power: push(h.power, g.watts, SENSOR_LEN),
            fan: push(h.fan, g.fanPct ?? NaN, SENSOR_LEN),
            vram: push(h.vram, g.vramUsed / 1024 ** 3, SENSOR_LEN),
          }))
        const m = split(s)
        setHist((h) => ({
          cpu: push(h.cpu, s.cpu),
          gpu: push(h.gpu, s.gpu?.util ?? 0),
          ram: push(h.ram, ((m.appsGb + m.cacheGb) / m.totalGb) * 100),
          vram: push(h.vram, s.gpu ? (s.gpu.vramUsed / s.gpu.vramTotal) * 100 : 0),
          cores: [...h.cores.slice(-(LEN - 1)), s.cpuCores],
        }))
      } catch (e) {
        if (alive) setError(String(e))
      }
    }
    run()
    const id = setInterval(() => !appHidden() && run(), 1000)
    return () => {
      alive = false
      clearInterval(id)
    }
  }, [])

  async function optimize(): Promise<OptimizeResult> {
    if (!isTauri()) return { ok: false, message: "Optimize runs in the Supercharger window, not the browser preview" }
    try {
      return readReply(await invoke<ServiceReply>("optimize"))
    } catch (e) {
      return { ok: false, message: String(e) }
    }
  }

  return { snap, hist, sensors, error, optimize }
}
