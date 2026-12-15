import CountUp from "@/components/bits/CountUp"
import { deltas, MEASURES } from "@/lib/before-after"
import type { BAState } from "@/lib/use-before-after"
import { cn } from "@/lib/utils"
import { Button } from "@/ui/Button"
import { Row } from "@/ui/Row"

const STEP: Record<BAState["phase"], string> = {
  idle: "",
  before: "Measuring before",
  change: "Applying",
  settle: "Letting the PC settle",
  after: "Measuring after",
  done: "Done",
}

/** The measurement of the batch just applied, one short ruled line per reading: before, after, and the change. Nothing while idle. */
export function BeforeAfterRows({ state, onClose }: { state: BAState; onClose: () => void }) {
  if (state.phase === "idle") return null
  const busy = state.phase !== "done"
  const rows = state.before && state.after ? deltas(state.before, state.after) : []
  const close = (
    <Button variant="text" onClick={onClose} disabled={busy}>
      Close
    </Button>
  )
  if (busy) return <Row title={STEP[state.phase]} sentence="Running the latency, CPU and GPU tests and reading memory. About half a minute." />
  if (!state.after) return <Row title="Not measured" sentence={state.note ?? "The change did not apply."} control={close} />
  if (rows.length === 0) return <Row title="Nothing to compare" sentence="No measurement could run both times." control={close} />
  return (
    <section aria-label="Before and after" className="mb-6 border-t border-border">
      {rows.map((r, i) => {
        const m = MEASURES.find((x) => x.key === r.key)!
        const tone = r.verdict === "better" ? "text-status-ok" : r.verdict === "worse" ? "text-destructive" : "text-muted-foreground"
        return (
          <div key={r.key} className="flex min-h-11 items-center gap-5 border-b border-border px-3 py-1 text-14">
            <span className="min-w-0 flex-1 font-semibold">{r.label}</span>
            <span className="w-67.5 font-mono tabular-nums">
              <span className="text-muted-foreground">{r.before.toFixed(m.digits)}</span>
              <span aria-label="becomes"> → </span>
              <CountUp from={r.before} to={r.after} decimals={m.digits} duration={1.2} trigger="load" />
              {r.unit}
            </span>
            <span className={cn("w-16 text-right tabular-nums", tone)}>
              {r.pct > 0 ? "+" : ""}
              {r.pct}%
            </span>
            <span className="flex w-20 justify-end">{i === 0 && close}</span>
          </div>
        )
      })}
    </section>
  )
}
