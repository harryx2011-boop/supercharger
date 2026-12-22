// The before/after result (plan Q87), shown under a tweak batch or a level apply: each
// measurement before and after, the change in plain words, the after value ticking in.
import { ArrowDown, ArrowUp, Equals } from "@phosphor-icons/react"
import CountUp from "@/components/bits/CountUp"
import { Panel } from "@/components/ui/panel"
import { StatusPill } from "@/components/ui/status-pill"
import { deltas, MEASURES } from "@/lib/before-after"
import type { BAState } from "@/lib/use-before-after"
import { cn } from "@/lib/utils"

const STEP: Record<BAState["phase"], string> = {
  idle: "",
  before: "Measuring before",
  change: "Applying",
  settle: "Letting the PC settle",
  after: "Measuring after",
  done: "Done",
}

export function BeforeAfterPanel({ state, title = "Before and after" }: { state: BAState; title?: string }) {
  if (state.phase === "idle") return null
  const busy = state.phase !== "done"
  const failed = !busy && !state.after
  const rows = state.before && state.after ? deltas(state.before, state.after) : []
  return (
    <Panel
      title={title}
      action={
        <span className="flex items-center gap-2">
          {state.sample && <StatusPill tone="idle" live={false}>Sample data</StatusPill>}
          <StatusPill tone={busy ? "busy" : failed ? "error" : "ok"}>{failed ? "Not applied" : STEP[state.phase]}</StatusPill>
        </span>
      }
      flush
    >
      {busy ? (
        <p className="px-5 py-6 text-sm text-muted-foreground">Running the latency, CPU and GPU tests and reading memory. This takes about half a minute.</p>
      ) : failed ? (
        <p className="px-5 py-6 text-sm text-destructive" role="status">{state.note ?? "The change did not apply."}</p>
      ) : rows.length === 0 ? (
        <p className="px-5 py-6 text-sm text-muted-foreground">No measurement could run both times, so there is nothing to compare.</p>
      ) : (
        <div className="divide-y">
          {rows.map((r) => {
            const m = MEASURES.find((x) => x.key === r.key)!
            const Icon = r.verdict === "same" ? Equals : r.pct < 0 ? ArrowDown : ArrowUp
            return (
              <div key={r.key} className="grid grid-cols-[1fr_auto_auto_7rem] items-center gap-4 px-5 py-2.5 text-sm">
                <span className="text-muted-foreground">{r.label}</span>
                <span className="tabular text-muted-foreground">{r.before.toFixed(m.digits)}{r.unit}</span>
                <span className="tabular font-medium">
                  <CountUp from={r.before} to={r.after} decimals={m.digits} duration={1.2} trigger="load" />
                  {r.unit}
                </span>
                <span
                  className={cn(
                    "tabular flex items-center justify-end gap-1 font-medium [&_svg]:size-3.5",
                    r.verdict === "better" ? "text-[var(--status-ok)]" : r.verdict === "worse" ? "text-destructive" : "text-muted-foreground",
                  )}
                >
                  <Icon />
                  {r.verdict === "same" ? "No change" : `${r.pct > 0 ? "+" : ""}${r.pct}%`}
                </span>
              </div>
            )
          })}
        </div>
      )}
      {state.note && !failed && <p className="border-t px-5 py-3 text-xs text-muted-foreground">{state.note}</p>}
    </Panel>
  )
}
