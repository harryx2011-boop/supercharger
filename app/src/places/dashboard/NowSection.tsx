import { useState, type ReactNode } from "react"
import { Spark, gb } from "@/components/charts"
import { freedLabel, split, type OptimizeResult } from "@/lib/live"
import { Button } from "@/ui/Button"
import { Row } from "@/ui/Row"
import { Section } from "@/ui/Section"
import type { Live } from "../registry"
import { readings } from "./dashboard-rules"

type Metric = { title: string; sentence: string; value: string; data: number[]; color: string }

/** The reading at the left, the last minute drawn on the ground beside it. */
function MetricRow({ m, control }: { m: Metric; control?: ReactNode }) {
  return (
    <Row
      title={m.title}
      sentence={m.sentence}
      columns={[
        { width: 88, children: <span className="block text-right font-mono text-20 font-semibold tabular-nums">{m.value}</span> },
        { width: 320, children: <Spark data={m.data} color={m.color} className="h-12" /> },
      ]}
      control={<div className="flex w-28 justify-end">{control}</div>}
    />
  )
}

/** CPU, GPU, VRAM and memory right now, each with its last minute, then the ten small readings as label and value lines. */
export function NowSection({ live }: { live: Live }) {
  const { snap, hist, optimize } = live
  const [result, setResult] = useState<OptimizeResult | null>(null)
  const [busy, setBusy] = useState(false)
  if (!snap) return null
  const m = split(snap)
  const g = snap.gpu

  async function run() {
    setBusy(true)
    setResult(await optimize())
    setBusy(false)
  }

  const metrics: Metric[] = [
    { title: "CPU", sentence: `${snap.cpuCores.length || "All"} logical cores`, value: `${Math.round(snap.cpu)}%`, data: hist.cpu, color: "var(--chart-4)" },
    { title: "GPU", sentence: g ? `${g.name}, ${Math.round(g.tempC)} °C, ${Math.round(g.watts)} W` : "No NVIDIA GPU found", value: g ? `${Math.round(g.util)}%` : "None", data: hist.gpu, color: "var(--chart-3)" },
    { title: "VRAM", sentence: g ? `${gb(g.vramUsed / 1024 ** 3)} of ${Math.round(g.vramTotal / 1024 ** 3)} GB` : "Needs an NVIDIA GPU", value: g ? `${Math.round((g.vramUsed / g.vramTotal) * 100)}%` : "None", data: hist.vram, color: "var(--chart-5)" },
  ]
  return (
    <Section title="Now">
      {metrics.map((x) => (
        <MetricRow key={x.title} m={x} />
      ))}
      <MetricRow
        m={{ title: "Memory", sentence: `${gb(m.freeGb)} ready to use of ${Math.round(m.totalGb)} GB${result ? `. ${result.ok ? freedLabel(result.freedMb) : result.message}` : ""}`, value: `${Math.round(((m.appsGb + m.cacheGb) / m.totalGb) * 100)}%`, data: hist.ram, color: "var(--foreground)" }}
        control={
          <Button variant="action" disabled={busy} onClick={run}>
            {busy ? "Optimizing…" : "Optimize"}
          </Button>
        }
      />
      <div className="@container"><dl className="grid grid-cols-1 gap-x-12 @min-[820px]:grid-cols-2">
        {readings(snap).map((r) => (
          <div key={r.label} className="flex min-h-11 items-center justify-between gap-4 border-b border-border px-3 py-2">
            <dt className="text-14 text-muted-foreground">{r.label}</dt>
            <dd className="font-mono text-14 tabular-nums">{r.value}</dd>
          </div>
        ))}
      </dl></div>
    </Section>
  )
}
