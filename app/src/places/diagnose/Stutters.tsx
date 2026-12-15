// Stutters: each saved hitch or hang as a dated row; the open one shows its top suspects with their
// evidence and the 30 seconds around it.
import { useState } from "react"
import { DotMeter } from "@/components/brand/dot-bolt"
import { Spark } from "@/components/charts"
import { Focusable } from "@/components/focusable"
import { useCall } from "@/lib/api/call"
import { useNav } from "@/lib/nav"
import { KIND, sampleStutter, sampleStutters, stutterFocus, whatHappened, type Stutter, type StutterRow } from "@/features/diagnose/diag"
import { Notice } from "@/ui/Notice"
import { Row } from "@/ui/Row"
import { Section } from "@/ui/Section"
import { Loaded } from "../safety/Loaded"
import { when } from "../safety/when"

const LINES: { key: keyof Omit<Stutter["series"], "t" | "throttle">; label: string; color: string }[] = [
  { key: "cpu", label: "CPU %", color: "var(--chart-4)" },
  { key: "dpcPct", label: "Interrupt time %", color: "var(--chart-5)" },
  { key: "hardFaults", label: "Hard faults", color: "var(--chart-3)" },
  { key: "gpuClockMhz", label: "GPU clock MHz", color: "var(--chart-1)" },
  { key: "gpuTempC", label: "GPU °C", color: "var(--destructive)" },
]

export function StutterDetailView({ d }: { d: Stutter }) {
  const top = d.suspects[0]?.score || 1
  return (
    <div className="flex flex-col gap-5 pt-3">
      <div>
        <h3 className="text-16 font-semibold">{whatHappened(d.t)}</h3>
        <p className="text-14 text-muted-foreground">
          {d.app} · {KIND[d.kind].toLowerCase()} · the {d.windowS} s around it
        </p>
      </div>
      {d.suspects.length === 0 ? (
        <p className="text-14 text-muted-foreground">Nothing stood out in those seconds.</p>
      ) : (
        <ol className="border-t border-border">
          {d.suspects.map((x, i) => (
            <li key={`${x.name}-${x.pid}`} className="flex items-start justify-between gap-4 border-b border-border py-3">
              <div className="min-w-0">
                <p className="text-14 font-semibold [overflow-wrap:anywhere]">
                  {i === 0 && <span className="mr-2 font-medium text-status-warn">Top suspect</span>}
                  {x.name}
                </p>
                <ul className="mt-1 flex flex-col gap-0.5 text-14 text-muted-foreground">
                  {x.evidence.map((e) => (
                    <li key={e}>{e}</li>
                  ))}
                </ul>
              </div>
              <DotMeter value={x.score} max={top} dots={8} className="mt-1.5 shrink-0" />
            </li>
          ))}
        </ol>
      )}
      <div className="grid grid-cols-3 gap-4 sm:grid-cols-5">
        {LINES.map((l) => (
          <div key={l.key} className="flex min-w-0 flex-col gap-1">
            <span className="text-14 text-muted-foreground">{l.label}</span>
            <Spark data={d.series[l.key]} color={l.color} domain={["auto", "auto"]} label={l.label} className="h-14" />
          </div>
        ))}
      </div>
    </div>
  )
}

function StutterDetail({ id }: { id: string }) {
  const s = useCall<Stutter>("stutter_get", { id }, () => sampleStutter(id))
  return (
    <Loaded res={s.res} what="this stutter" reload={s.reload} rows={2}>
      {(d) => <StutterDetailView d={d} />}
    </Loaded>
  )
}

/** The kind and the summary, unless the summary already opens with the kind. */
const stutterLine = (r: StutterRow) => (r.summary.toLowerCase().startsWith(KIND[r.kind].toLowerCase().slice(0, 7)) ? r.summary : `${KIND[r.kind]} · ${r.summary}`)

type StutterListProps = { rows: StutterRow[]; openId: string | null; onOpen: (id: string | null) => void }

export function StutterList({ rows, openId, onOpen }: StutterListProps) {
  if (!rows.length) return <Notice kind="empty" message="No stutters saved. Supercharger keeps watching in the background." />
  return (
    <ol>
      {rows.map((r) => (
        <li key={r.id}>
          <Focusable id={`stutter:${r.id}`} className="rounded-none">
            <Row
              title={r.app}
              sentence={stutterLine(r)}
              columns={[{ width: 160, children: <time className="font-mono tabular text-14 text-muted-foreground">{when(r.t)}</time> }]}
              expanded={r.id === openId}
              onToggle={() => onOpen(r.id === openId ? null : r.id)}
              detail={
                <div className="-mx-3 -mb-4 bg-card px-3 pb-4">
                  <StutterDetail id={r.id} />
                </div>
              }
            />
          </Focusable>
        </li>
      ))}
    </ol>
  )
}

export function Stutters() {
  const list = useCall<StutterRow[]>("stutters_list", {}, sampleStutters, 30_000)
  const nav = useNav()
  const [picked, setPicked] = useState<{ id: string | null; seq: number } | null>(null)
  const want = stutterFocus(nav.focus)
  return (
    <Section title="Stutters">
      <Loaded res={list.res} what="your stutters" reload={list.reload} rows={3}>
        {(rows) => {
          const openId = picked?.seq === nav.seq ? picked.id : want && rows.some((r) => r.id === want) ? want : (rows[0]?.id ?? null)
          return <StutterList rows={rows} openId={openId} onOpen={(id) => setPicked({ id, seq: nav.seq })} />
        }}
      </Loaded>
    </Section>
  )
}
