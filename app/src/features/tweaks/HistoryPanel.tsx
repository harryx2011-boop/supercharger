// Dated batch history with per-tweak undo and Undo all (plan Q88). An undo is one more batch
// (the opposite state for that tweak), so it shows up here too.
import { useState } from "react"
import { ArrowCounterClockwise, ClockCounterClockwise } from "@phosphor-icons/react"
import { Resolved, SampleMark } from "@/components/res-state"
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@/components/ui/alert-dialog"
import { Button } from "@/components/ui/button"
import { Panel } from "@/components/ui/panel"
import { hasData, type Res } from "@/lib/api/call"
import { toDate } from "@/features/dashboard/levels"
import { tweaksInHistory, type Batch } from "./queue"

type Props = {
  res: Res<Batch[]> | null
  names: Map<string, string>
  busy: boolean
  onUndo: (id: string, wasOn: boolean) => void
  onUndoAll: () => void
}

export function HistoryPanel({ res, names, busy, onUndo, onUndoAll }: Props) {
  const [askAll, setAskAll] = useState(false)
  const count = hasData(res) ? tweaksInHistory(res.data) : 0
  return (
    <Panel
      title="History"
      description="Every batch you applied, newest first."
      action={
        <span className="flex items-center gap-2">
          <SampleMark res={res} />
          <Button variant="outline" size="sm" className="rounded-full" disabled={busy || !count} onClick={() => setAskAll(true)}>
            <ArrowCounterClockwise /> Undo all
          </Button>
        </span>
      }
      flush
    >
      <Resolved res={res} what="tweak history" compact>
        {(batches) =>
          batches.length === 0 ? (
            <p className="flex items-center gap-2 px-5 py-6 text-sm text-muted-foreground">
              <ClockCounterClockwise className="size-4" /> Nothing applied yet.
            </p>
          ) : (
            <ol className="divide-y">
              {batches.map((b) => (
                <li key={b.batchId} className="flex flex-col gap-2 px-5 py-3">
                  <p className="text-xs text-muted-foreground">
                    {toDate(b.t).toLocaleString("en-US", { dateStyle: "medium", timeStyle: "short" })}
                    {b.restorePoint ? " · restore point made" : " · no restore point (Windows allows one a day)"}
                  </p>
                  <ul className="flex flex-col gap-1">
                    {[...b.on.map((id) => [id, true] as const), ...b.off.map((id) => [id, false] as const)].map(([id, on]) => (
                      <li key={id} className="flex items-center justify-between gap-3 text-sm">
                        <span className="min-w-0 truncate">
                          <span className="text-muted-foreground">{on ? "Turned on" : "Turned off"}</span> {names.get(id) ?? id}
                        </span>
                        <Button variant="ghost" size="xs" className="rounded-full" disabled={busy} onClick={() => onUndo(id, on)}>
                          Undo
                        </Button>
                      </li>
                    ))}
                  </ul>
                </li>
              ))}
            </ol>
          )
        }
      </Resolved>
      <AlertDialog open={askAll} onOpenChange={setAskAll}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>Undo all {count} tweak{count === 1 ? "" : "s"}?</AlertDialogTitle>
            <AlertDialogDescription>Each one goes back to how it was before Supercharger changed it. Windows asks for permission first.</AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel className="rounded-full">Keep them</AlertDialogCancel>
            <AlertDialogAction className="rounded-full" onClick={onUndoAll}>Undo all</AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </Panel>
  )
}
