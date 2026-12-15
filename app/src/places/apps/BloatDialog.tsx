import { useEffect, useState } from "react"
import { AlertDialog } from "radix-ui"
import { Checkbox } from "@/components/ui/checkbox"
import { bloatChanges, defaultBloat, START, TAG, type Bloat, type StartType } from "@/features/taskmgr/services"
import { cn } from "@/lib/utils"
import { Button } from "@/ui/Button"
import { Modal } from "./Modal"

type Props = { open: boolean; onOpenChange: (v: boolean) => void; bloat: Bloat[]; onApply: (changes: { name: string; startType: StartType }[]) => void }

const TONE = { safe: "text-status-ok", caution: "text-status-warn", leave_on: "text-muted-foreground" } as const

/** The curated bloat list as one reviewed batch: each service, how it starts now and after, its tag and why. Safe ones start ticked. */
export function BloatDialog({ open, onOpenChange, bloat, onApply }: Props) {
  const [picked, setPicked] = useState<Set<string>>(new Set())
  useEffect(() => {
    if (open) setPicked(defaultBloat(bloat))
  }, [open, bloat])
  const changes = bloatChanges(bloat, picked)
  const todo = bloat.filter((b) => b.startType !== b.recommended)
  const flip = (name: string, on: boolean) =>
    setPicked((s) => {
      const n = new Set(s)
      if (on) n.add(name)
      else n.delete(name)
      return n
    })

  return (
    <Modal
      open={open}
      onOpenChange={onOpenChange}
      wide
      title="Services Windows runs that you likely never use"
      description="Tick the ones to change. Windows asks for permission once for the batch, and the whole batch can be undone on the Safety page."
      footer={
        <>
          <AlertDialog.Cancel asChild>
            <Button variant="text">Back</Button>
          </AlertDialog.Cancel>
          <AlertDialog.Action asChild>
            <Button variant="action" disabled={!changes.length} onClick={() => onApply(changes)}>
              Change {changes.length} service{changes.length === 1 ? "" : "s"}
            </Button>
          </AlertDialog.Action>
        </>
      }
    >
      {todo.length === 0 ? (
        <p className="text-14 text-muted-foreground">Every service on the list is already set the way it recommends.</p>
      ) : (
        <ul className="scroll-thin -mx-2 flex max-h-80 flex-col overflow-auto border-y border-border">
          {todo.map((b) => (
            <li key={b.name} className="border-b border-border last:border-b-0">
              <label className="flex items-start gap-3 px-2 py-3">
                <Checkbox className="mt-0.5" checked={picked.has(b.name)} onCheckedChange={(v) => flip(b.name, v === true)} />
                <span className="flex min-w-0 flex-1 flex-col gap-0.5">
                  <span className="flex flex-wrap items-baseline gap-x-3">
                    <span className="text-14 font-semibold">{b.display}</span>
                    <span className={cn("text-14", TONE[b.tag])}>{TAG[b.tag]}</span>
                  </span>
                  <span className="text-14 text-muted-foreground">{b.why}</span>
                </span>
                <span className="shrink-0 text-right text-14 text-muted-foreground">
                  {START[b.startType]} to <span className="text-foreground">{START[b.recommended]}</span>
                </span>
              </label>
            </li>
          ))}
        </ul>
      )}
    </Modal>
  )
}
