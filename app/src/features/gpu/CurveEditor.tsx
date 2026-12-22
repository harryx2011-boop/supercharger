// Per-point V/F curve editor (plan Q61). Drag a point up or down, or cap the curve at
// a voltage (undervolt). Math: curve-math.ts (spec S8, S9). Apply sends only changed points.
// Keyboard: Tab to the curve, Left/Right pick a point, Up/Down move it one 15 MHz bin.
import { useEffect, useRef, useState } from "react"
import { Button } from "@/components/ui/button"
import { Panel } from "@/components/ui/panel"
import { Slider } from "@/components/ui/slider"
import { StatusPill } from "@/components/ui/status-pill"
import { changedDeltas } from "./apply"
import { ApplyBar } from "./ApplyBar"
import { capAt, dragPoint, type CurvePoint } from "./curve-math"
import type { useCurve } from "./use-curve"

const W = 800
const H = 300
const PAD = 36
// What the service accepts: +-990 MHz in 15 MHz bins (point 0 is its anchor and never written).
const LIMITS = { binKhz: 15000, minDeltaKhz: -990000, maxDeltaKhz: 990000 }
const MHZ = (khz: number) => Math.round(khz / 1000)

export function CurveEditor({ curve, onApplied }: { curve: ReturnType<typeof useCurve>; onApplied: () => void }) {
  const { stock, source, note } = curve
  const [pts, setPts] = useState<CurvePoint[]>([])
  const [drag, setDrag] = useState<number | null>(null)
  const [focus, setFocus] = useState(1)
  const [capIdx, setCapIdx] = useState(0)
  const ref = useRef<SVGSVGElement>(null)
  const dots = useRef<(SVGCircleElement | null)[]>([])

  useEffect(() => {
    setPts(stock)
    setCapIdx(Math.min(stock.length - 1, Math.round(stock.length * 0.6)))
  }, [stock])

  if (pts.length < 2) return null
  const v0 = pts[0].uv
  const v1 = pts[pts.length - 1].uv
  const fMax = 2400000
  const x = (uv: number) => PAD + ((uv - v0) / (v1 - v0)) * (W - 2 * PAD)
  const y = (khz: number) => H - PAD - (khz / fMax) * (H - 2 * PAD)
  const line = (c: CurvePoint[]) => c.map((p) => `${x(p.uv)},${y(p.khz)}`).join(" ")
  const changed = changedDeltas(stock, pts).length > 0

  function move(e: React.PointerEvent) {
    if (drag === null) return
    if (e.buttons !== 1) return setDrag(null)
    const box = ref.current!.getBoundingClientRect()
    const vy = ((e.clientY - box.top) / box.height) * H
    const khz = ((H - PAD - vy) / (H - 2 * PAD)) * fMax
    setPts((c) => dragPoint(c, drag, khz - c[drag].khz, LIMITS))
  }

  function key(e: React.KeyboardEvent, i: number) {
    const step = { ArrowUp: 1, ArrowDown: -1 }[e.key]
    const go = { ArrowRight: 1, ArrowLeft: -1 }[e.key]
    if (step) setPts((c) => dragPoint(c, i, step * LIMITS.binKhz, LIMITS))
    if (go) {
      const next = Math.min(pts.length - 1, Math.max(1, i + go))
      setFocus(next)
      dots.current[next]?.focus()
    }
    if (step || go) e.preventDefault()
  }

  return (
    <Panel
      title="Voltage curve"
      description="Each dot is a voltage step. Drag a dot to change its clock, or cap the curve to undervolt."
      action={<StatusPill tone={source === "live" ? "ok" : "idle"} live={false}>{source === "live" ? `Your GPU · ${pts.length} points` : "Sample curve"}</StatusPill>}
    >
      <div className="overflow-x-auto">
        <svg
          ref={ref}
          viewBox={`0 0 ${W} ${H}`}
          className="w-full min-w-[560px] touch-none select-none"
          onPointerMove={move}
          onPointerUp={() => setDrag(null)}
          onPointerLeave={() => setDrag(null)}
          onPointerCancel={() => setDrag(null)}
        >
          {[500, 1000, 1500, 2000].map((f) => (
            <g key={f}>
              <line x1={PAD} x2={W - PAD} y1={y(f * 1000)} y2={y(f * 1000)} stroke="var(--border)" />
              <text x={4} y={y(f * 1000) + 4} className="fill-muted-foreground text-[11px]">{f}</text>
            </g>
          ))}
          <polyline points={line(stock)} fill="none" stroke="var(--muted-foreground)" strokeDasharray="4 4" strokeWidth={1.5} />
          <polyline points={line(pts)} fill="none" stroke="var(--primary)" strokeWidth={2} />
          <line x1={x(pts[capIdx].uv)} x2={x(pts[capIdx].uv)} y1={PAD} y2={H - PAD} stroke="var(--surge)" strokeDasharray="2 4" />
          {pts.map((p, i) =>
            i === 0 ? (
              // Point 0 anchors the curve; the service never writes it, so it is not editable.
              <circle key={p.uv} cx={x(p.uv)} cy={y(p.khz)} r={3.5} fill="var(--muted-foreground)" />
            ) : (
              <circle
                key={p.uv}
                ref={(el) => void (dots.current[i] = el)}
                cx={x(p.uv)}
                cy={y(p.khz)}
                r={drag === i ? 6 : 3.5}
                fill={p.deltaKhz ? "var(--primary)" : "var(--foreground)"}
                tabIndex={i === focus ? 0 : -1}
                role="slider"
                aria-label={`${Math.round(p.uv / 1000)} mV`}
                aria-valuenow={MHZ(p.khz)}
                aria-valuetext={`${MHZ(p.khz)} MHz`}
                aria-orientation="vertical"
                className="cursor-ns-resize outline-none focus-visible:stroke-ring focus-visible:stroke-[3px]"
                onFocus={() => setFocus(i)}
                onKeyDown={(e) => key(e, i)}
                onPointerDown={(e) => {
                  e.currentTarget.ownerSVGElement?.setPointerCapture(e.pointerId)
                  setFocus(i)
                  setDrag(i)
                }}
              />
            ),
          )}
          <text x={W - PAD} y={H - 8} textAnchor="end" className="fill-muted-foreground text-[11px]">
            {Math.round(v0 / 1000)}–{Math.round(v1 / 1000)} mV
          </text>
        </svg>
      </div>

      <div className="mt-4 flex flex-wrap items-center gap-4">
        <div className="flex min-w-64 flex-1 items-center gap-3 text-sm">
          <span className="text-muted-foreground">Cap at</span>
          <Slider value={[capIdx]} min={0} max={pts.length - 1} step={1} onValueChange={([v]) => setCapIdx(v)} className="flex-1" aria-label="Cap voltage" />
          <span className="tabular w-36 text-right">
            {Math.round(pts[capIdx].uv / 1000)} mV · {MHZ(pts[capIdx].khz)} MHz
          </span>
        </div>
        <Button variant="outline" className="rounded-full" onClick={() => setPts((c) => capAt(c, c[capIdx].uv, LIMITS))}>
          Cap curve here
        </Button>
        <Button variant="ghost" className="rounded-full" disabled={!changed} onClick={() => setPts(stock)}>
          Undo edits
        </Button>
      </div>
      {/* Only a curve read from the card may be written back; never the sample stand-in. */}
      <ApplyBar
        className="mt-4"
        label="Apply curve"
        disabled={!changed || source !== "live"}
        onApplied={onApplied}
        action={() => ({ kind: "set_curve", deltas: changedDeltas(stock, pts) })}
      />
      {note && <p className="mt-3 text-xs text-muted-foreground">Could not read your curve: {note}</p>}
    </Panel>
  )
}
