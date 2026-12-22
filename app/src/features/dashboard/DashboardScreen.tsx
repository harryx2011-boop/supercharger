// Dashboard (plan Q60): opens on the culprit list (v0.3 Q98, Q102), then the active profile,
// then the dial and health side by side (Q76, Q80), the memory panel and the live graphs.
import { useState } from "react"
import { Lightning } from "@phosphor-icons/react"
import { Button } from "@/components/ui/button"
import { Panel } from "@/components/ui/panel"
import { CompositionBar, Legend, Spark, gb } from "@/components/charts"
import { Readouts } from "@/components/readouts"
import { BeforeAfterPanel } from "@/components/before-after-panel"
import { freedLabel, split, type OptimizeResult } from "@/lib/live"
import { useBeforeAfter } from "@/lib/use-before-after"
import { latestSnap, type useLive } from "@/lib/use-live"
import { CulpritList } from "./CulpritList"
import { HealthPanel } from "./HealthPanel"
import { LevelDial } from "./LevelDial"
import { ProfileBar } from "./ProfileBar"

export function DashboardScreen({ live }: { live: ReturnType<typeof useLive> }) {
  const { snap, hist, optimize } = live
  const ba = useBeforeAfter(latestSnap)
  const [result, setResult] = useState<OptimizeResult | null>(null)
  const [busy, setBusy] = useState(false)
  if (!snap) return null
  const m = split(snap)

  async function run() {
    setBusy(true)
    setResult(await optimize())
    setBusy(false)
  }

  return (
    <div className="flex flex-col gap-6">
      <CulpritList />
      <ProfileBar />
      <div className="grid gap-6 xl:grid-cols-[auto_1fr]">
        <LevelDial ba={ba} />
        {/* Health beside the dial: what the PC is set to, and whether it is well, at a glance. */}
        <HealthPanel live={live} />
      </div>

      <BeforeAfterPanel state={ba.state} title="Level change, before and after" />

      <section className="flex flex-col gap-5 rounded-3xl border bg-card p-7">
          <div className="flex flex-wrap items-end gap-6">
            <div>
              <p className="text-sm text-muted-foreground">Memory ready to use</p>
              <p className="tabular text-5xl font-semibold tracking-tight">
                {gb(m.freeGb)}
                <span className="ml-2 text-2xl font-normal text-muted-foreground">of {Math.round(m.totalGb)} GB</span>
              </p>
            </div>
            <div className="ml-auto flex items-center gap-4">
              {result && (
                <span className="tabular max-w-64 text-sm text-muted-foreground">
                  {result.ok ? freedLabel(result.freedMb) : result.message}
                </span>
              )}
              <Button size="lg" className="h-12 rounded-full px-7 text-base" onClick={run} disabled={busy}>
                <Lightning /> Optimize
              </Button>
            </div>
          </div>
          <CompositionBar s={m} className="h-5" />
          <Legend s={m} />
          <Readouts snap={snap} only={["Uptime", "Download", "Upload", "Disk read", "Disk write"]} className="rounded-2xl" />
        </section>

      <div className="grid gap-4 md:grid-cols-3">
        <Metric title="CPU" value={`${Math.round(snap.cpu)}%`} data={hist.cpu} color="var(--chart-4)" />
        <Metric
          title="GPU"
          value={snap.gpu ? `${Math.round(snap.gpu.util)}%` : "None"}
          sub={snap.gpu ? `${Math.round(snap.gpu.tempC)} °C · ${Math.round(snap.gpu.watts)} W` : "No NVIDIA GPU found"}
          data={hist.gpu}
          color="var(--chart-3)"
        />
        <Metric
          title="VRAM"
          value={snap.gpu ? gb(snap.gpu.vramUsed / 1024 ** 3) : "None"}
          sub={snap.gpu ? `of ${Math.round(snap.gpu.vramTotal / 1024 ** 3)} GB` : undefined}
          data={hist.vram}
          color="var(--chart-5)"
        />
      </div>
    </div>
  )
}

function Metric({ title, value, sub, data, color }: { title: string; value: string; sub?: string; data: number[]; color?: string }) {
  return (
    <Panel title={title} action={<span className="tabular text-lg font-semibold">{value}</span>}>
      <Spark data={data} color={color} className="h-20" />
      {sub && <p className="tabular mt-2 text-xs text-muted-foreground">{sub}</p>}
    </Panel>
  )
}
