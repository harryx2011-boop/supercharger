// Analytics tab (plan step 5): readouts, 24/7 history as an LED heatmap and hourly bars,
// and right-now bar graphs. History comes from the service; the live parts keep running
// when it is missing (spec edge case).
import { useEffect, useState } from "react"
import { DotBolt } from "@/components/brand/dot-bolt"
import { Readouts } from "@/components/readouts"
import { EmptyState } from "@/components/ui/empty-state"
import { Panel } from "@/components/ui/panel"
import { Segmented } from "@/components/ui/segmented"
import { fetchHistory, METRICS, type HistoryResult, type MetricKey } from "@/lib/history"
import type { useLive } from "@/lib/use-live"
import { coreGrid, dayHours, diskBars, topApps, weekGrid } from "./analytics-data"
import { CoreBars, DiskBars, HourBars, TopAppsBars } from "./Bars"
import { Heatmap } from "./Heatmap"


// Colour follows the entity across the app: RAM white, CPU blue, GPU green, the rest grey.
const COLOR: Partial<Record<MetricKey, string>> = { ram_used_pct: "var(--foreground)", cpu_pct: "var(--chart-4)", gpu_pct: "var(--chart-3)" }
const HOUR_COLS = Array.from({ length: 24 }, (_, h) => (h % 6 ? "" : String(h).padStart(2, "0")))

function useHistory() {
  const [day, setDay] = useState<HistoryResult | null>(null)
  const [week, setWeek] = useState<HistoryResult | null>(null)
  useEffect(() => {
    let alive = true
    const load = async () => {
      const [d, w] = await Promise.all([fetchHistory("day"), fetchHistory("week")])
      if (alive) (setDay(d), setWeek(w))
    }
    load()
    const id = setInterval(load, 5 * 60_000)
    return () => {
      alive = false
      clearInterval(id)
    }
  }, [])
  return { day, week }
}

export function AnalyticsScreen({ live }: { live: ReturnType<typeof useLive> }) {
  const { snap, hist } = live
  const { day, week } = useHistory()
  const [metric, setMetric] = useState<MetricKey>("ram_used_pct")
  if (!snap) return null
  const m = METRICS.find((x) => x.key === metric)!
  const fmt = (v: number | null) => (v === null ? "no data" : `${v.toFixed(m.unit === "%" ? 0 : 1)}${m.unit}`)
  const failed = [day, week].find((r) => r && !r.ok)
  const sample = week?.ok && week.source === "sample"
  const recent = hist.cores.slice(-60)
  const padded = [...Array.from({ length: 60 - recent.length }, () => [] as number[]), ...recent]

  return (
    <div className="flex flex-col gap-6">
      <Readouts snap={snap} />

      <Panel
        title="History"
        description={sample ? "Sample data shaped like a working day; the app window shows your PC's history." : "Averages the Supercharger service keeps, day and night."}
        action={<Segmented aria-label="History metric" size="sm" value={metric} onValueChange={(v) => setMetric(v as MetricKey)} options={METRICS.map((x) => ({ value: x.key, label: x.label }))} />}
      >
        {failed && !failed.ok ? (
          <EmptyState icon={<DotBolt size={22} />} title={failed.message} description="The live charts below keep running." className="py-10" />
        ) : (
          <div className="grid gap-8 lg:grid-cols-[3fr_2fr]">
            <section className="flex min-w-0 flex-col gap-3">
              <h3 className="text-sm text-muted-foreground">Past 7 days, by hour</h3>
              {week?.ok && (
                <Heatmap
                  label={`${m.label} by hour, past 7 days`}
                  rows={weekGrid(week.buckets, metric)}
                  cols={HOUR_COLS}
                  low="Low"
                  high="High"
                  describe={(r, c, i) => `${r.label} ${String(i).padStart(2, "0")}:00 · ${m.label} ${fmt(c.value)}`}
                />
              )}
            </section>
            <section className="flex min-w-0 flex-col gap-3">
              <h3 className="text-sm text-muted-foreground">Last 24 hours, hourly average</h3>
              {day?.ok && <HourBars bars={dayHours(day.buckets, metric)} color={COLOR[metric] ?? "var(--muted-foreground)"} unit={m.unit} />}
            </section>
          </div>
        )}
      </Panel>

      <div className="grid items-start gap-4 lg:grid-cols-2">
        <Panel title="Apps by memory" description="The 10 biggest right now">
          <TopAppsBars apps={topApps(snap.procs)} />
        </Panel>
        <Panel title="CPU cores" description={snap.cpuCores.length ? `${snap.cpuCores.length} logical cores, right now` : "Needs the updated app"}>
          <CoreBars cores={snap.cpuCores} />
        </Panel>
      </div>

      <div className="grid items-start gap-4 lg:grid-cols-[3fr_2fr]">
        <Panel title="CPU cores, last minute" description="One column per second, newest on the right.">
          {snap.cpuCores.length > 0 && (
            <Heatmap
              label="CPU load per core, last minute"
              rows={coreGrid(padded)}
              cols={padded.map(() => "")}
              low="Idle"
              high="Full"
              describe={(r, c, i) => `${r.label}, ${60 - i} s ago · ${c.value === null ? "no data" : `${Math.round(c.value)}%`}`}
            />
          )}
        </Panel>
        <Panel title="Disk space" description={snap.disks.length ? undefined : "Needs the updated app"}>
          <DiskBars disks={diskBars(snap.disks)} />
        </Panel>
      </div>
    </div>
  )
}
