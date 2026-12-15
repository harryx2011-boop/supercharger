// Loads GPU 0's V/F curve (spec S11) in the app window; a sample curve, marked as
// sample, in a browser or when the read fails. `reload` re-reads it after an apply.
import { useCallback, useEffect, useState } from "react"
import { invoke, isTauri } from "@tauri-apps/api/core"
import type { CurvePoint } from "./curve-math"

type Wire = { uv: number; khz: number; deltaKhz: number }

// Shape of the 2070 SUPER stock curve the spike read: 128 points, 6.25 mV apart, flat at 1980 MHz.
function sampleCurve(): CurvePoint[] {
  return Array.from({ length: 128 }, (_, i) => {
    const uv = 450000 + i * 6250
    const t = Math.min(1, i / 94)
    const khz = Math.round((450000 + (1980000 - 450000) * Math.sqrt(t)) / 15000) * 15000
    return { uv, khz, deltaKhz: 0 }
  })
}

export function useCurve() {
  const [stock, setStock] = useState<CurvePoint[]>([])
  const [source, setSource] = useState<"live" | "sample">("sample")
  const [note, setNote] = useState<string | null>(null)

  const reload = useCallback(() => {
    if (!isTauri()) {
      setStock(sampleCurve())
      return
    }
    invoke<Wire[]>("gpu_curve")
      .then((pts) => {
        if (pts.length < 2) throw new Error(`only ${pts.length} point(s) read; the layout may not fit this GPU`)
        setStock(pts)
        setSource("live")
        setNote(null)
      })
      .catch((e) => {
        setStock(sampleCurve())
        setSource("sample")
        setNote(String(e))
      })
  }, [])

  useEffect(reload, [reload])

  return { stock, source, note, reload }
}
