import { useEffect, useState } from "react"
import { AlertDialog } from "radix-ui"
import { Checkbox } from "@/components/ui/checkbox"
import { coresFromMask, maskFromCores } from "@/features/taskmgr/procs"
import { Button } from "@/ui/Button"
import { Modal } from "./Modal"

type Props = { open: boolean; onOpenChange: (v: boolean) => void; label: string; cores: number; mask: number; onApply: (mask: number) => void }

/** Which CPU cores a process may run on, as a grid of ticks; All cores and Second half are the two quick picks. */
export function CoresDialog({ open, onOpenChange, label, cores, mask, onApply }: Props) {
  const [ticks, setTicks] = useState<boolean[]>([])
  useEffect(() => {
    if (open) setTicks(coresFromMask(mask || 2 ** cores - 1, cores))
  }, [open, mask, cores])
  const none = !ticks.some(Boolean)
  return (
    <Modal
      open={open}
      onOpenChange={onOpenChange}
      title={`CPU cores for ${label}`}
      description="It runs only on the ticked cores until it restarts."
      footer={
        <>
          <AlertDialog.Cancel asChild>
            <Button variant="text">Cancel</Button>
          </AlertDialog.Cancel>
          <AlertDialog.Action asChild>
            <Button variant="action" disabled={none} onClick={() => onApply(maskFromCores(ticks))}>
              Use these cores
            </Button>
          </AlertDialog.Action>
        </>
      }
    >
      <div className="grid grid-cols-4 gap-x-3 gap-y-2 sm:grid-cols-8">
        {ticks.map((on, i) => (
          <label key={i} className="flex items-center gap-2 text-14">
            <Checkbox checked={on} onCheckedChange={(v) => setTicks((t) => t.map((x, j) => (j === i ? v === true : x)))} />
            <span className="font-mono tabular-nums">{i}</span>
          </label>
        ))}
      </div>
      <div className="flex gap-2">
        <Button onClick={() => setTicks(ticks.map(() => true))}>All cores</Button>
        <Button onClick={() => setTicks(ticks.map((_, i) => i >= ticks.length / 2))}>Second half</Button>
      </div>
    </Modal>
  )
}
