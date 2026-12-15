import { Button } from "@/ui/Button"
import { ApplyBar } from "@/ui/ApplyBar"
import { barText, waiting, type Edits } from "./queue"

type GpuApplyBarProps = { edits: Edits; busy: boolean; onApply: () => void; onDiscard: () => void }

/** The one bar of the GPU place: what waits, Discard, and Apply. Windows asks before each write. */
export function GpuApplyBar({ edits, busy, onApply, onDiscard }: GpuApplyBarProps) {
  const names = waiting(edits)
  const n = names.length
  return (
    <ApplyBar open={n > 0}>
      <p className="min-w-0 text-14">
        <span role="status" className="font-semibold">
          {barText(n)}
        </span>{" "}
        <span className="text-muted-foreground">{names.join(", ")}. Windows asks before each part is written.</span>
      </p>
      <div className="flex shrink-0 items-center gap-2">
        <Button variant="text" disabled={busy} onClick={onDiscard}>
          Discard
        </Button>
        <Button variant="action" disabled={busy} onClick={onApply}>
          {busy ? "Applying…" : `Apply ${n} change${n === 1 ? "" : "s"}`}
        </Button>
      </div>
    </ApplyBar>
  )
}
