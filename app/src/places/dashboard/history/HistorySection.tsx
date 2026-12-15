import { useCallback, useEffect, useRef, useState, type ReactNode } from "react"
import { coreGrid, dayHours, weekGrid } from "@/features/analytics/analytics-data"
import { fetchHistory, METRICS, type HistoryResult, type MetricKey } from "@/lib/history"
import { Notice } from "@/ui/Notice"
import { RiskFilter } from "@/ui/RiskFilter"
import { RowSkeleton } from "@/ui/RowSkeleton"
import { Section } from "@/ui/Section"
import type { Live } from "../../registry"
import { CoreBars, HourBars } from "./Bars"
import { Heatmap } from "./Heatmap"

// Colour follows the entity across the app: RAM white, CPU blue, GPU green, the rest grey.
const COLOR: Partial<Record<MetricKey, string>> = { ram_used_pct: "var(--foreground)", cpu_pct: "var(--chart-4)", gpu_pct: "var(--chart-3)" }
const HOUR_COLS = Array.from({ length: 24 }, (_, h) => (h % 6 ? "" : String(h).padStart(2, "0")))
type Ok = Extract<HistoryResult, { ok: true }>

/** The day and the week from the service, re-read every 5 minutes. A failed read keeps the last good one and says why. */
function useHistory() {
  const [day, setDay] = useState<Ok | null>(null)
  const [week, setWeek] = useState<Ok | null>(null)
  const [error, setError] = useState<string | null>(null)
  const alive = useRef(true)
  const load = useCallback(async () => {
    const [d, w] = await Promise.all([fetchHistory("day"), fetchHistory("week")])
    if (!alive.current) return
    if (d.ok) setDay(d)
    if (w.ok) setWeek(w)
    const failed = [d, w].find((r) => !r.ok)
    setError(failed && !failed.ok ? failed.message : null)
  }, [])
  useEffect(() => {
    alive.current = true
    load()
    const id = setInterval(load, 5 * 60_000)
    return () => {
      alive.current = false
      clearInterval(id)
    }
  }, [load])
  return { day, week, error, reload: load }
}

function Chart({ title, children }: { title: string; children: ReactNode }) {
  return (
    <div className="flex min-w-0 flex-col gap-3">
      <h3 className="text-16 font-semibold">{title}</h3>
      {children}
    </div>
  )
}

/** The week by hour, the last 24 hours, every core right now and every core over the last minute; one metric choice drives the first two. */
export function HistorySection({ live }: { live: Live }) {
  const { snap, hist } = live
  const { day, week, error, reload } = useHistory()
  const [metric, setMetric] = useState<MetricKey>("ram_used_pct")
  if (!snap) return null
  const m = METRICS.find((x) => x.key === metric)!
  const fmt = (v: number | null) => (v === null ? "no data" : `${v.toFixed(m.unit === "%" ? 0 : 1)}${m.unit}`)
  const recent = hist.cores.slice(-60)
  const padded = [...Array.from({ length: 60 - recent.length }, () => [] as number[]), ...recent]
  const loading = !day && !week && !error

  return (
    <div id="history" className="@container scroll-mt-4">
      <Section title="History">
        <div className="flex flex-col gap-10 py-6">
          <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
            <RiskFilter label="History metric" options={METRICS.map((x) => ({ id: x.key, label: x.label }))} value={metric} onChange={(id) => setMetric(id as MetricKey)} />
          </div>
          {error && <Notice kind="error" message={`${error}${day || week ? " Showing the last good reading." : " The live charts below keep running."}`} action={{ label: "Retry", onClick: reload }} />}
          {loading ? (
            <RowSkeleton count={3} />
          ) : (
            <>
              {week && (
                <Chart title="Past 7 days, by hour">
                  <Heatmap
                    label={`${m.label} by hour, past 7 days`}
                    rows={weekGrid(week.buckets, metric)}
                    cols={HOUR_COLS}
                    low="Low"
                    high="High"
                    describe={(r, c, i) => `${r.label} ${String(i).padStart(2, "0")}:00, ${m.label} ${fmt(c.value)}`}
                  />
                </Chart>
              )}
              <div className="grid gap-10 @min-[820px]:grid-cols-2">
                {day && (
                  <Chart title="Last 24 hours, hourly average">
                    <HourBars bars={dayHours(day.buckets, metric)} color={COLOR[metric] ?? "var(--muted-foreground)"} unit={m.unit} />
                  </Chart>
                )}
                {snap.cpuCores.length > 0 && (
                  <Chart title="CPU cores, right now">
                    <CoreBars cores={snap.cpuCores} />
                  </Chart>
                )}
              </div>
            </>
          )}
          {snap.cpuCores.length > 0 && (
            <Chart title="CPU cores, last minute">
              <Heatmap
                label="CPU load per core, last minute"
                rows={coreGrid(padded)}
                cols={padded.map(() => "")}
                low="Idle"
                high="Full"
                describe={(r, c, i) => `${r.label}, ${60 - i} s ago, ${c.value === null ? "no data" : `${Math.round(c.value)}%`}`}
              />
            </Chart>
          )}
        </div>
      </Section>
    </div>
  )
}
