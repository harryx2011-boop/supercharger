import { useState } from "react"
import { toDate } from "@/features/dashboard/levels"
import { tweaksInHistory, type Batch } from "@/features/tweaks/queue"
import { hasData, type Res } from "@/lib/api/call"
import { Button } from "@/ui/Button"
import { Notice } from "@/ui/Notice"
import { Row } from "@/ui/Row"
import { RowSkeleton } from "@/ui/RowSkeleton"
import { Section } from "@/ui/Section"
import { Modal, ModalAction, ModalCancel } from "./Modal"

type HistoryPaneProps = {
  res: Res<Batch[]> | null
  reload: () => void
  /** Tweak id to name; an id with no name reads as the id. */
  names: Map<string, string>
  busy: boolean
  /** One change back: the tweak id and whether the batch turned it on. */
  onUndo: (id: string, wasOn: boolean) => void
  onUndoAll: () => void
  /** A one-line result under the list head, such as "That change is already undone." */
  note: string | null
}

const when = (t: Batch["t"]) => toDate(t).toLocaleString("en-US", { dateStyle: "medium", timeStyle: "short" })

/** What Windows did about the restore point. The engine stores its own words: "created #7" or "skipped: <why>". */
function restoreWords(rp: Batch["restorePoint"]): string {
  if (rp === true || (typeof rp === "string" && rp.startsWith("created"))) return "restore point made"
  const why = typeof rp === "string" ? rp.replace(/^skipped:\s*/, "").replace(/\s*\(#\d+\)$/, "") : "Windows allows one a day"
  return `no restore point (${why})`
}

/** The History tab: every batch Harry applied, newest first, one ruled row per change with its Undo. */
export function HistoryPane({ res, reload, names, busy, onUndo, onUndoAll, note }: HistoryPaneProps) {
  const [askAll, setAskAll] = useState(false)
  if (!res) return <RowSkeleton />
  if (res.kind === "unbuilt") return <Notice kind="error" message="This build cannot read the tweak history yet." />
  if (res.kind === "error") return <Notice kind="error" message={`Could not read the history. ${res.message}`} action={{ label: "Retry", onClick: reload }} />
  if (!hasData(res)) return null

  const count = tweaksInHistory(res.data)
  if (res.data.length === 0) return <Notice kind="empty" message="Nothing applied yet." />
  return (
    <div className="flex flex-col gap-6">
      <div className="flex items-center justify-between gap-4">
        <p role="status" className="min-w-0 text-14 text-fg-2">
          {note}
        </p>
        <Button disabled={busy || count === 0} onClick={() => setAskAll(true)}>
          Undo all
        </Button>
      </div>
      {res.data.map((b) => (
        <Section key={b.batchId} title={when(b.t)}>
          {[...b.on.map((id) => [id, true] as const), ...b.off.map((id) => [id, false] as const)].map(([id, on]) => (
            <Row
              key={id}
              title={names.get(id) ?? id}
              sentence={`${on ? "Turned on" : "Turned off"} · ${restoreWords(b.restorePoint)}`}
              control={
                <Button disabled={busy} onClick={() => onUndo(id, on)} aria-label={`Undo ${names.get(id) ?? id}`}>
                  Undo
                </Button>
              }
            />
          ))}
        </Section>
      ))}
      <Modal
        open={askAll}
        onOpenChange={setAskAll}
        title={`Undo all ${count} tweak${count === 1 ? "" : "s"}?`}
        description="Each one goes back to how it was before Supercharger changed it. Windows asks for permission first."
        actions={
          <>
            <ModalCancel asChild>
              <Button>Keep them</Button>
            </ModalCancel>
            <ModalAction asChild>
              <Button variant="action" onClick={onUndoAll}>
                Undo all
              </Button>
            </ModalAction>
          </>
        }
      />
    </div>
  )
}
