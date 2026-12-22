// Small fan-curve editor (spec F6): up to 8 temperature -> speed points, or Auto.
// Sliders are the shadcn part; the preview line is a plain SVG polyline.
import { useState } from "react"
import { Plus, X } from "@phosphor-icons/react"
import { Button } from "@/components/ui/button"
import { Slider } from "@/components/ui/slider"
import { Switch } from "@/components/ui/switch"
import { fanAction, type FanPoint } from "./apply"
import { ApplyBar } from "./ApplyBar"

const MAX = 8
const START: FanPoint[] = [
  { tempC: 40, speedPct: 30 },
  { tempC: 60, speedPct: 50 },
  { tempC: 75, speedPct: 75 },
  { tempC: 85, speedPct: 100 },
]

/** `auto` is the card's current fan policy (snapshot `fanAuto`), the toggle's starting point. */
export function FanCurve({ fans, auto: cardAuto, onApplied }: { fans: number; auto: boolean; onApplied: () => void }) {
  const [auto, setAuto] = useState(cardAuto)
  const [pts, setPts] = useState(START)
  const sorted = [...pts].sort((a, b) => a.tempC - b.tempC)
  const set = (i: number, p: Partial<FanPoint>) => setPts((c) => c.map((q, j) => (j === i ? { ...q, ...p } : q)))
  const line = sorted.map((p) => `${((p.tempC - 20) / 80) * 100},${100 - p.speedPct}`).join(" ")

  return (
    <div className="flex flex-col gap-4">
      <label className="flex items-center justify-between gap-3 text-sm">
        <span>
          Automatic
          <span className="block text-xs text-muted-foreground">{fans ? `The driver runs your ${fans > 1 ? `${fans} fans` : "fan"}.` : "The driver runs the fans."}</span>
        </span>
        <Switch checked={auto} onCheckedChange={setAuto} aria-label="Automatic fan" />
      </label>

      {!auto && (
        <>
          <svg viewBox="0 0 100 100" preserveAspectRatio="none" className="h-16 w-full rounded-lg bg-muted/40" aria-hidden>
            <polyline points={line} fill="none" stroke="var(--foreground)" strokeWidth={1.5} vectorEffect="non-scaling-stroke" />
          </svg>
          <div className="flex flex-col gap-3">
            {pts.map((p, i) => (
              <div key={i} className="grid grid-cols-[1fr_1fr_auto] items-center gap-3 text-xs">
                <div className="flex flex-col gap-1.5">
                  <span className="tabular text-muted-foreground">{p.tempC} °C</span>
                  <Slider value={[p.tempC]} min={20} max={100} step={1} onValueChange={([v]) => set(i, { tempC: v })} aria-label={`Point ${i + 1} temperature`} />
                </div>
                <div className="flex flex-col gap-1.5">
                  <span className="tabular text-muted-foreground">{p.speedPct}% speed</span>
                  <Slider value={[p.speedPct]} min={0} max={100} step={1} onValueChange={([v]) => set(i, { speedPct: v })} aria-label={`Point ${i + 1} speed`} />
                </div>
                <Button variant="ghost" size="icon" className="size-7 rounded-full" disabled={pts.length <= 2} onClick={() => setPts((c) => c.filter((_, j) => j !== i))} aria-label={`Remove point ${i + 1}`}>
                  <X />
                </Button>
              </div>
            ))}
          </div>
          <Button
            variant="outline"
            size="sm"
            className="self-start rounded-full"
            disabled={pts.length >= MAX}
            onClick={() => setPts((c) => [...c, { tempC: Math.min(100, sorted[sorted.length - 1].tempC + 5), speedPct: 100 }])}
          >
            <Plus /> Add point
          </Button>
        </>
      )}
      <ApplyBar label={auto ? "Apply automatic" : "Apply fan curve"} onApplied={onApplied} action={() => fanAction(pts, auto)} />
    </div>
  )
}
