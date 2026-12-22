// Which CPU cores a process may run on (plan Q77), as a grid of ticks. shadcn alert-dialog + checkbox.
import { useEffect, useState } from "react"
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
import { Checkbox } from "@/components/ui/checkbox"
import { coresFromMask, maskFromCores } from "./procs"

type Props = { open: boolean; onOpenChange: (v: boolean) => void; label: string; cores: number; mask: number; onApply: (mask: number) => void }

export function CoresDialog({ open, onOpenChange, label, cores, mask, onApply }: Props) {
  const [ticks, setTicks] = useState<boolean[]>([])
  useEffect(() => {
    if (open) setTicks(coresFromMask(mask || 2 ** cores - 1, cores))
  }, [open, mask, cores])
  const none = !ticks.some(Boolean)
  return (
    <AlertDialog open={open} onOpenChange={onOpenChange}>
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>CPU cores for {label}</AlertDialogTitle>
          <AlertDialogDescription>It runs only on the ticked cores until it restarts.</AlertDialogDescription>
        </AlertDialogHeader>
        <div className="grid grid-cols-4 gap-2 sm:grid-cols-8">
          {ticks.map((on, i) => (
            <label key={i} className="flex items-center gap-1.5 text-sm">
              <Checkbox checked={on} onCheckedChange={(v) => setTicks((t) => t.map((x, j) => (j === i ? v === true : x)))} />
              <span className="tabular">{i}</span>
            </label>
          ))}
        </div>
        <div className="flex gap-2">
          <Button variant="outline" size="sm" className="rounded-full" onClick={() => setTicks(ticks.map(() => true))}>All cores</Button>
          <Button variant="outline" size="sm" className="rounded-full" onClick={() => setTicks(ticks.map((_, i) => i >= ticks.length / 2))}>Second half</Button>
        </div>
        <AlertDialogFooter>
          <AlertDialogCancel className="rounded-full">Cancel</AlertDialogCancel>
          <AlertDialogAction className="rounded-full" disabled={none} onClick={() => onApply(maskFromCores(ticks))}>
            Use these cores
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  )
}
