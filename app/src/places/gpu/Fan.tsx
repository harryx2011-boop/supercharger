// The fan: the driver's automatic curve, or up to eight temperature to speed points of your own.
// A change waits for the one Apply bar.
import type { FanPoint } from "@/features/gpu/apply"
import { Button } from "@/ui/Button"
import { Row } from "@/ui/Row"
import { Switch } from "@/ui/Switch"
import { fanEdit, type FanEdit } from "./queue"
import { Range } from "./Range"

const MAX = 8
const MIN = 2
const START: FanPoint[] = [
  { tempC: 40, speedPct: 30 },
  { tempC: 60, speedPct: 50 },
  { tempC: 75, speedPct: 75 },
  { tempC: 85, speedPct: 100 },
]

type FanRowsProps = {
  fans: number
  /** The card's current fan policy: the starting point of the switch. */
  cardAuto: boolean
  /** null = untouched. */
  edit: FanEdit | null
  onEdit: (e: FanEdit | null) => void
}

function Preview({ points }: { points: FanPoint[] }) {
  const line = [...points]
    .sort((a, b) => a.tempC - b.tempC)
    .map((p) => `${((p.tempC - 20) / 80) * 100},${100 - p.speedPct}`)
    .join(" ")
  return (
    <svg viewBox="0 0 100 100" preserveAspectRatio="none" className="h-16 w-full rounded-sm border border-border" aria-hidden>
      <polyline points={line} fill="none" stroke="var(--foreground)" strokeWidth={1.5} vectorEffect="non-scaling-stroke" />
    </svg>
  )
}

export function FanRows({ fans, cardAuto, edit, onEdit }: FanRowsProps) {
  const auto = edit ? edit.auto : cardAuto
  const pts = edit?.points ?? START
  const set = (i: number, p: Partial<FanPoint>) => onEdit({ auto: false, points: pts.map((q, j) => (j === i ? { ...q, ...p } : q)) })
  const sorted = [...pts].sort((a, b) => a.tempC - b.tempC)
  return (
    <>
      <Row
        title="Automatic"
        sentence={fans ? `The driver runs your ${fans > 1 ? `${fans} fans` : "fan"}.` : "The driver runs the fans."}
        pending={!!edit}
        control={
          <>
            <span className="w-7 text-right text-14">{auto ? "On" : "Off"}</span>
            <Switch checked={auto} pending={!!edit} onCheckedChange={(a) => onEdit(fanEdit(a, pts, cardAuto))} label="Automatic fan" />
          </>
        }
      />
      {!auto && (
        <div className="flex flex-col gap-4 border-b border-border px-3 py-4">
          <Preview points={pts} />
          <ol className="flex flex-col gap-3">
            {pts.map((p, i) => (
              <li key={i} className="grid grid-cols-[1fr_1fr_auto] items-end gap-4 text-14">
                <div className="flex flex-col gap-1">
                  <span className="font-mono tabular text-muted-foreground">{p.tempC} °C</span>
                  <Range label={`Point ${i + 1} temperature`} value={p.tempC} min={20} max={100} step={1} onChange={(v) => set(i, { tempC: v })} />
                </div>
                <div className="flex flex-col gap-1">
                  <span className="font-mono tabular text-muted-foreground">{p.speedPct}% speed</span>
                  <Range label={`Point ${i + 1} speed`} value={p.speedPct} min={0} max={100} step={1} onChange={(v) => set(i, { speedPct: v })} />
                </div>
                <Button variant="text" aria-label={`Remove point ${i + 1}`} disabled={pts.length <= MIN} onClick={() => onEdit({ auto: false, points: pts.filter((_, j) => j !== i) })}>
                  Remove
                </Button>
              </li>
            ))}
          </ol>
          <Button className="self-start" disabled={pts.length >= MAX} onClick={() => onEdit({ auto: false, points: [...pts, { tempC: Math.min(100, sorted[sorted.length - 1].tempC + 5), speedPct: 100 }] })}>
            Add point
          </Button>
        </div>
      )}
    </>
  )
}
