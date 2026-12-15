import { ApplyBar } from "@/ui/ApplyBar"
import { Button } from "@/ui/Button"
import { RunStages, type Stage } from "@/ui/RunStages"
import { applyingText, doneBar, pendingCount, waitingBar, type Outcome, type Pending } from "./applyBar"
import type { Tweak } from "@/features/tweaks/queue"
import { Tick } from "./Tick"

/** What the bar is doing. `waiting` is not stored: it follows from the queue. */
export type BarPhase = { kind: "idle" } | { kind: "applying"; count: number; /** One row per change; absent when the run reports no progress. */ stages?: Stage[] } | { kind: "done"; outcome: Outcome; undoable: boolean }

type OptimizeBarProps = {
  pending: Pending
  tweaks: Tweak[]
  phase: BarPhase
  measure: boolean
  onMeasure: (on: boolean) => void
  onDiscard: () => void
  onApply: () => void
  onUndo: () => void
  onHistory: () => void
  onDismiss: () => void
  onRestartExplorer: () => void
}

/** The one bar of the place: waiting, applying, or what landed. Applying locks every button. */
export function OptimizeBar({ pending, tweaks, phase, measure, onMeasure, onDiscard, onApply, onUndo, onHistory, onDismiss, onRestartExplorer }: OptimizeBarProps) {
  const count = pendingCount(pending)
  if (phase.kind === "applying") {
    return (
      <ApplyBar open>
        <div className="min-w-0 flex-1">
          <p role="status" className="text-14 font-semibold">
            {applyingText(phase.count)}
          </p>
          {phase.stages && (
            <div className="mt-2 max-h-44 overflow-y-auto">
              <RunStages label="What is being applied" stages={phase.stages} hue="var(--primary)" />
            </div>
          )}
        </div>
        <div className="flex items-center gap-2">
          <Button variant="text" disabled>
            Discard
          </Button>
          <Button variant="action" disabled>
            Applying…
          </Button>
        </div>
      </ApplyBar>
    )
  }
  if (count > 0) {
    const w = waitingBar(pending, tweaks)
    return (
      <ApplyBar open>
        <p className="min-w-0 text-14">
          <span role="status" className="font-semibold">
            {w.title}
          </span>{" "}
          <span className="text-muted-foreground">
            {w.hint}
            {w.note && ` · ${w.note}`}
          </span>
        </p>
        <div className="flex shrink-0 items-center gap-3">
          <Tick checked={measure} onChange={onMeasure}>
            Measure the effect
          </Tick>
          <Button variant="text" onClick={onDiscard}>
            Discard
          </Button>
          <Button variant="action" onClick={onApply}>
            Apply {count} change{count === 1 ? "" : "s"}
          </Button>
        </div>
      </ApplyBar>
    )
  }
  if (phase.kind === "done") {
    const d = doneBar(phase.outcome)
    return (
      <ApplyBar open>
        <p className="min-w-0 text-14">
          <span role="status" className="font-semibold">
            {d.title}
          </span>{" "}
          <span className="text-muted-foreground">{[d.detail, d.note].filter(Boolean).join(" ")}</span>
        </p>
        <div className="flex shrink-0 items-center gap-1">
          {d.canUndo && phase.undoable && (
            <Button variant="text" onClick={onUndo}>
              Undo
            </Button>
          )}
          <Button variant="text" onClick={onHistory}>
            See history
          </Button>
          <Button variant="text" onClick={onDismiss}>
            Dismiss
          </Button>
          {d.restartExplorer && (
            <Button variant="action" onClick={onRestartExplorer}>
              Restart Explorer
            </Button>
          )}
        </div>
      </ApplyBar>
    )
  }
  return <ApplyBar open={false}>{null}</ApplyBar>
}
