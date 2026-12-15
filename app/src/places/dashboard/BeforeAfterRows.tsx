import { deltas, MEASURES, type Verdict } from "@/lib/before-after"
import type { BAState } from "@/lib/use-before-after"
import { cn } from "@/lib/utils"
import { Notice } from "@/ui/Notice"
import { Row } from "@/ui/Row"

const STEP: Record<BAState["phase"], string> = {
  idle: "",
  before: "Measuring before",
  change: "Applying",
  settle: "Letting the PC settle",
  after: "Measuring after",
  done: "Done",
}

const VERDICT: Record<Verdict, string> = { better: "Better", worse: "Worse", same: "No change" }
const TONE: Record<Verdict, string> = { better: "text-status-ok", worse: "text-destructive", same: "text-muted-foreground" }

const GRID = "minmax(0,1fr) 96px 96px 128px"

/** The level change measured: each reading before and after, and the change as a word first, then the percent. Nothing is drawn while idle. */
export function BeforeAfterRows({ state }: { state: BAState }) {
  if (state.phase === "idle") return null
  const busy = state.phase !== "done"
  if (busy) return <Row title={STEP[state.phase]} sentence="Running the latency, CPU and GPU tests and reading memory. This takes about half a minute." />
  if (!state.after) return <Notice kind="error" message={state.note ?? "The change did not apply."} />
  const rows = state.before ? deltas(state.before, state.after) : []
  if (rows.length === 0) return <Notice kind="empty" message="No measurement could run both times, so there is nothing to compare." />
  return (
    <div role="table" aria-label="Before and after">
      <div className="grid h-9 items-center gap-x-5 border-b border-border px-3 text-14 text-muted-foreground" style={{ gridTemplateColumns: GRID }}>
        <span />
        <span className="text-right">Before</span>
        <span className="text-right">After</span>
        <span className="text-right">Change</span>
      </div>
      {rows.map((r) => {
        const m = MEASURES.find((x) => x.key === r.key)!
        return (
          <div key={r.key} className="grid min-h-12 items-center gap-x-5 border-b border-border px-3 py-2" style={{ gridTemplateColumns: GRID }}>
            <span className="text-14">{r.label}</span>
            <span className="text-right font-mono text-14 tabular-nums text-muted-foreground">
              {r.before.toFixed(m.digits)}
              {r.unit}
            </span>
            <span className="text-right font-mono text-14 tabular-nums">
              {r.after.toFixed(m.digits)}
              {r.unit}
            </span>
            <span className={cn("text-right text-14", TONE[r.verdict])}>
              {VERDICT[r.verdict]}
              {r.verdict !== "same" && <span className="font-mono tabular-nums"> {r.pct > 0 ? "+" : ""}{r.pct}%</span>}
            </span>
          </div>
        )
      })}
      {state.note && <p className="px-3 py-3 text-14 text-muted-foreground">{state.note}</p>}
    </div>
  )
}
