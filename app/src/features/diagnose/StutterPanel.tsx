// Stutters (plan 2026-11-09-v0.3, goal 2): each saved hitch or hang, and for the one picked
// "What happened at 21:14": the top suspects with their evidence and the 30 s around it.
import { useState } from "react"
import { Warning } from "@phosphor-icons/react"
import { DotMeter } from "@/components/brand/dot-bolt"
import { Spark } from "@/components/charts"
import { Focusable } from "@/components/focusable"
import { Resolved, SampleMark } from "@/components/res-state"
import { Panel } from "@/components/ui/panel"
import { useCall } from "@/lib/api/call"
import { useNav } from "@/lib/nav"
import { cn } from "@/lib/utils"
import { toDate } from "@/features/dashboard/levels"
import { KIND, sampleStutter, sampleStutters, stutterFocus, whatHappened, type Stutter, type StutterRow } from "./diag"

export function StutterPanel() {
  const list = useCall<StutterRow[]>("stutters_list", {}, sampleStutters, 30_000)
  const nav = useNav()
  const [picked, setPicked] = useState<{ id: string; seq: number } | null>(null)
  const want = stutterFocus(nav.focus)

  return (
    <Panel title="Stutters" description="Saved when a game hitches or a window stops responding." action={<SampleMark res={list.res} />} flush>
      <Resolved res={list.res} what="stutters" compact>
        {(rows) => {
          if (!rows.length) return <p className="px-5 py-8 text-sm text-muted-foreground">No stutters saved. Supercharger keeps watching in the background.</p>
          const sel = (picked?.seq === nav.seq ? picked.id : null) ?? (want && rows.some((r) => r.id === want) ? want : rows[0].id)
          return (
            <div className="grid lg:grid-cols-[18rem_minmax(0,1fr)]">
              <ol className="flex flex-col border-b lg:border-r lg:border-b-0" aria-label="Saved stutters">
                {rows.map((r) => (
                  <li key={r.id}>
                    <button
                      type="button"
                      onClick={() => setPicked({ id: r.id, seq: nav.seq })}
                      aria-current={r.id === sel || undefined}
                      className={cn("flex w-full flex-col gap-0.5 border-b px-5 py-3 text-left transition-colors last:border-b-0 hover:bg-muted/50", r.id === sel && "bg-muted")}
                    >
                      <span className="text-sm font-medium">{r.app}</span>
                      <span className="text-xs text-muted-foreground">
                        {toDate(r.t).toLocaleString("en-GB", { weekday: "short", hour: "2-digit", minute: "2-digit" })} · {KIND[r.kind]}
                      </span>
                      <span className="truncate text-xs text-muted-foreground">{r.summary}</span>
                    </button>
                  </li>
                ))}
              </ol>
              <Focusable id={`stutter:${sel}`} className="rounded-none">
                <Detail id={sel} />
              </Focusable>
            </div>
          )
        }}
      </Resolved>
    </Panel>
  )
}

const LINES: { key: keyof Omit<Stutter["series"], "t" | "throttle">; label: string; color: string }[] = [
  { key: "cpu", label: "CPU %", color: "var(--chart-4)" },
  { key: "dpcPct", label: "Interrupt time %", color: "var(--chart-5)" },
  { key: "hardFaults", label: "Hard faults", color: "var(--chart-3)" },
  { key: "gpuClockMhz", label: "GPU clock MHz", color: "var(--chart-1)" },
  { key: "gpuTempC", label: "GPU °C", color: "var(--destructive)" },
]

function Detail({ id }: { id: string }) {
  const s = useCall<Stutter>("stutter_get", { id }, () => sampleStutter(id))
  return (
    <div className="flex flex-col gap-5 p-6">
      <Resolved res={s.res} what="this stutter" compact>
        {(d) => {
          const top = d.suspects[0]?.score || 1
          return (
            <>
              <div>
                <h3 className="text-2xl font-semibold tracking-tight">{whatHappened(d.t)}</h3>
                <p className="text-sm text-muted-foreground">
                  {d.app} · {KIND[d.kind].toLowerCase()} · the {d.windowS} s around it
                </p>
              </div>
              {d.suspects.length === 0 ? (
                <p className="text-sm text-muted-foreground">Nothing stood out in those seconds.</p>
              ) : (
                <ol className="flex flex-col divide-y rounded-2xl border">
                  {d.suspects.map((x, i) => (
                    <li key={`${x.name}-${x.pid}`} className="flex flex-col gap-1.5 px-4 py-3">
                      <span className="flex items-center gap-3">
                        {i === 0 && <Warning className="size-4 text-[var(--status-warn)]" aria-label="Top suspect" />}
                        <span className="min-w-0 flex-1 truncate font-medium">{x.name}</span>
                        <DotMeter value={x.score} max={top} dots={8} />
                      </span>
                      <ul className="flex flex-col gap-0.5 text-sm text-muted-foreground">
                        {x.evidence.map((e) => <li key={e}>{e}</li>)}
                      </ul>
                    </li>
                  ))}
                </ol>
              )}
              <div className="grid grid-cols-2 gap-3 md:grid-cols-5">
                {LINES.map((l) => (
                  <div key={l.key} className="flex flex-col gap-1">
                    <span className="text-xs text-muted-foreground">{l.label}</span>
                    <Spark data={d.series[l.key]} color={l.color} domain={["auto", "auto"]} label={l.label} className="h-14" />
                  </div>
                ))}
              </div>
            </>
          )
        }}
      </Resolved>
    </div>
  )
}
