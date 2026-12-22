// Memory tab: the composition bar hero (Q29), a 60 s RAM chart and the full app list.
import { ListRow } from "@/components/ui/list-row"
import { Panel } from "@/components/ui/panel"
import { CompositionBar, Legend, Spark, gb } from "@/components/charts"
import { split } from "@/lib/live"
import type { useLive } from "@/lib/use-live"

const PARTS = [
  { name: "Apps", text: "Memory programs are using right now. Supercharger leaves it alone unless an app sits idle." },
  { name: "Cache", text: "Files Windows kept in case you open them again. It hands this back the moment an app needs it." },
  { name: "Free", text: "Empty memory, ready straight away." },
]

export function MemoryScreen({ live }: { live: ReturnType<typeof useLive> }) {
  const { snap, hist } = live
  if (!snap) return null
  const m = split(snap)

  return (
    <div className="flex flex-col gap-6">
      <section className="flex flex-col gap-5 rounded-3xl border bg-card p-7">
        <p className="tabular text-4xl font-semibold tracking-tight">
          {gb(m.appsGb)} <span className="text-xl font-normal text-muted-foreground">used by apps, of {Math.round(m.totalGb)} GB</span>
        </p>
        <CompositionBar s={m} className="h-6" />
        <Legend s={m} />
      </section>

      <div className="grid gap-4 lg:grid-cols-[2fr_1fr]">
        <Panel title="Last minute" description="Apps and cache together">
          <Spark data={hist.ram} color="var(--chart-5)" className="h-48" />
        </Panel>
        <Panel title="What the parts mean">
          <dl className="flex flex-col gap-3 text-sm">
            {PARTS.map((p) => (
              <div key={p.name}>
                <dt className="font-medium">{p.name}</dt>
                <dd className="text-muted-foreground">{p.text}</dd>
              </div>
            ))}
          </dl>
        </Panel>
      </div>

      <Panel title="Apps by memory" flush>
        <div className="divide-y">
          {snap.procs.map((p) => (
            <ListRow key={p.name} title={p.name} meta={<span className="tabular">{gb(p.bytes / 1024 ** 3)}</span>} />
          ))}
        </div>
      </Panel>
    </div>
  )
}
