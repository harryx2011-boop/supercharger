// Live GPU sensor graphs (plan Q92): clock, temperature, power, fan and VRAM over the last ten
// minutes, as small multiples (one scale each, never a dual axis), hover for a value.
import { Panel } from "@/components/ui/panel"
import { Spark } from "@/components/charts"
import type { Sensors } from "@/lib/use-live"

type Row = { key: keyof Sensors; label: string; unit: string; digits: number; color: string; domain: [number, number | "auto"] }

export function SensorGraphs({ sensors, vramTotalGb, limitW }: { sensors: Sensors; vramTotalGb: number; limitW: number }) {
  const rows: Row[] = [
    { key: "clock", label: "Core clock", unit: " MHz", digits: 0, color: "var(--chart-1)", domain: [0, "auto"] },
    { key: "temp", label: "Temperature", unit: " °C", digits: 0, color: "var(--chart-4)", domain: [20, 100] },
    { key: "power", label: "Power", unit: " W", digits: 0, color: "var(--chart-3)", domain: [0, Math.max(100, limitW)] },
    { key: "fan", label: "Fan", unit: "%", digits: 0, color: "var(--chart-5)", domain: [0, 100] },
    { key: "vram", label: "VRAM", unit: " GB", digits: 1, color: "var(--chart-5)", domain: [0, Math.max(1, vramTotalGb)] },
  ]
  const n = sensors.temp.length
  return (
    <Panel title="Sensors" description={n < 60 ? `Last ${n} seconds; the graphs fill up to ten minutes.` : `Last ${Math.round(n / 60)} minutes.`}>
      <div className="grid gap-4 sm:grid-cols-2 xl:grid-cols-5">
        {rows.map((r) => {
          const data = sensors[r.key]
          const now = data[data.length - 1]
          const shown = data.filter(Number.isFinite)
          return (
            <div key={r.key} className="flex flex-col gap-1">
              <div className="flex items-baseline justify-between gap-2">
                <span className="text-xs text-muted-foreground">{r.label}</span>
                <span className="tabular text-sm font-semibold">{now === undefined || !Number.isFinite(now) ? "—" : `${now.toFixed(r.digits)}${r.unit}`}</span>
              </div>
              {shown.length > 1 ? (
                <Spark data={data.map((v) => (Number.isFinite(v) ? Number(v.toFixed(r.digits)) : 0))} color={r.color} domain={r.domain} label={r.label} className="h-20" />
              ) : (
                <p className="flex h-20 items-center text-xs text-muted-foreground">{now === undefined ? "Waiting for a reading" : "This card does not report it"}</p>
              )}
            </div>
          )
        })}
      </div>
    </Panel>
  )
}
