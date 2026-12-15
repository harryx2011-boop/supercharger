// Library search (shadcn alert-dialog, Watermelon alert-dialog): both wrap the radix alert dialog
// this place already uses in Modal.tsx, restyled to the Ledger tokens. shadcn's own part is the
// old look and is deleted in part 4, and a new component file is outside this builder's folders.
import { useState } from "react"
import type { review } from "@/features/tweaks/queue"
import { Button } from "@/ui/Button"
import { Modal, ModalAction, ModalCancel } from "./Modal"
import { Tick } from "./Tick"

type ReviewDialogProps = {
  open: boolean
  onOpenChange: (open: boolean) => void
  summary: ReturnType<typeof review>
  /** Queued Windows settings that go with the tweaks. */
  settings: number
  onConfirm: () => void
}

/** The step before a high-risk tweak turns on: every queued change with its costs, and a tick that Harry understands the risk. */
export function ReviewDialog({ open, onOpenChange, summary: s, settings, onConfirm }: ReviewDialogProps) {
  const [understood, setUnderstood] = useState(false)
  const total = s.changes.length + settings
  return (
    <Modal
      open={open}
      onOpenChange={(v) => {
        onOpenChange(v)
        setUnderstood(false)
      }}
      title={`Apply ${total} change${total === 1 ? "" : "s"}?`}
      description="Windows asks for permission once. A restore point is made first when Windows allows one, and every change can be undone."
      actions={
        <>
          <ModalCancel asChild>
            <Button>Back</Button>
          </ModalCancel>
          <ModalAction asChild>
            <Button variant="action" disabled={s.expert > 0 && !understood} onClick={onConfirm}>
              Apply
            </Button>
          </ModalAction>
        </>
      }
    >
      <ul className="scroll-thin max-h-64 overflow-auto border-t border-border">
        {s.changes.map(({ tweak, to }) => (
          <li key={tweak.id} className="flex items-start justify-between gap-4 border-b border-border py-2.5 text-14">
            <span className="min-w-0">
              <span className="block font-semibold">{tweak.name}</span>
              {to && tweak.costs.length > 0 && <span className="block text-muted-foreground">Costs: {tweak.costs.join(", ")}</span>}
            </span>
            <span className={to ? "shrink-0 text-foreground" : "shrink-0 text-muted-foreground"}>{to ? "Turn on" : "Turn off"}</span>
          </li>
        ))}
        {settings > 0 && (
          <li className="border-b border-border py-2.5 text-14 text-muted-foreground">
            and {settings} Windows setting{settings === 1 ? "" : "s"}
          </li>
        )}
      </ul>
      <p className="text-14 text-fg-2">
        {s.reboot ? `${s.reboot} need${s.reboot === 1 ? "s" : ""} a restart to take effect. ` : ""}
        {s.costs.length ? `Together they cost: ${s.costs.join(", ")}.` : "No known costs."}
      </p>
      {s.expert > 0 && (
        <Tick checked={understood} onChange={setUnderstood}>
          <span className="text-foreground">
            I understand {s.expert} high-risk tweak{s.expert === 1 ? "" : "s"} can lower my PC's security or stability.
          </span>
        </Tick>
      )}
    </Modal>
  )
}
