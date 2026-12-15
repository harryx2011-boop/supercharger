// Live GPU sensors over the last ten minutes, one ruled row each with its own scale (never a dual axis).
import { Spark } from "@/components/charts"
import type { Sensors } from "@/lib/use-live"

type Line = { key: keyof Sensors; label: string; unit: string; digits: number; color: string; domain: [number, number | "auto"] }

type SensorRowsProps = { sensors: Sensors; vramTotalGb: number; limitW: number }

export function SensorRows({ sensors, vramTotalGb, limitW }: SensorRowsProps) {
  const lines: Line[] = [
    { key: "clock", label: "Core clock", unit: " MHz", digits: 0, color: "var(--chart-1)", domain: [0, "auto"] },
    { key: "temp", label: "Temperature", unit: " °C", digits: 0, color: "var(--chart-4)", domain: [20, 100] },
    { key: "power", label: "Power", unit: " W", digits: 0, color: "var(--chart-3)", domain: [0, Math.max(100, limitW)] },
    { key: "fan", label: "Fan", unit: "%", digits: 0, color: "var(--chart-5)", domain: [0, 100] },
    { key: "vram", label: "VRAM", unit: " GB", digits: 1, color: "var(--chart-5)", domain: [0, Math.max(1, vramTotalGb)] },
  ]
  const n = sensors.temp.length
  return (
    <>
      {lines.map((l) => {
        const data = sensors[l.key]
        const now = data[data.length - 1]
        const shown = data.filter(Number.isFinite)
        return (
          <div key={l.key} className="flex min-h-18 items-center gap-6 border-b border-border px-3 py-2.5">
            <span className="w-32 shrink-0 text-16 font-semibold">{l.label}</span>
            <span className="w-28 shrink-0 font-mono tabular text-16">{now === undefined || !Number.isFinite(now) ? "—" : `${now.toFixed(l.digits)}${l.unit}`}</span>
            {shown.length > 1 ? (
              <Spark data={data.map((v) => (Number.isFinite(v) ? Number(v.toFixed(l.digits)) : 0))} color={l.color} domain={l.domain} label={l.label} className="h-12 min-w-0 flex-1" />
            ) : (
              <span className="text-14 text-muted-foreground">{now === undefined ? "Waiting for a reading" : "This card does not report it"}</span>
            )}
          </div>
        )
      })}
      <p className="mt-3 text-14 text-muted-foreground">{n < 60 ? `Last ${n} seconds; the graphs fill up to ten minutes.` : `Last ${Math.round(n / 60)} minutes.`}</p>
    </>
  )
}
