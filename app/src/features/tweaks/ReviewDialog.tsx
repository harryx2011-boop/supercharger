// Review before the one Apply (plan Q68, Q70): every queued change with its costs, the reboot
// and admin counts, and an extra tick for Expert tweaks. shadcn alert-dialog + checkbox.
import { useState } from "react"
import { ShieldWarning } from "@phosphor-icons/react"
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
import { Badge } from "@/components/ui/badge"
import { Checkbox } from "@/components/ui/checkbox"
import type { review } from "./queue"

type Props = {
  open: boolean
  onOpenChange: (v: boolean) => void
  summary: ReturnType<typeof review>
  onApply: (measure: boolean) => void
}

export function ReviewDialog({ open, onOpenChange, summary, onApply }: Props) {
  const [expertOk, setExpertOk] = useState(false)
  const [measure, setMeasure] = useState(true)
  const s = summary
  return (
    <AlertDialog open={open} onOpenChange={(v) => (onOpenChange(v), setExpertOk(false))}>
      <AlertDialogContent className="sm:max-w-lg">
        <AlertDialogHeader>
          <AlertDialogTitle>
            Apply {s.changes.length} change{s.changes.length === 1 ? "" : "s"}
          </AlertDialogTitle>
          <AlertDialogDescription>
            Windows asks for permission once for the whole batch. A restore point is made first when Windows allows one, and every change can be undone here.
          </AlertDialogDescription>
        </AlertDialogHeader>
        <ul className="flex max-h-64 flex-col divide-y overflow-auto rounded-xl border text-sm">
          {s.changes.map(({ tweak, to }) => (
            <li key={tweak.id} className="flex items-start justify-between gap-3 px-3 py-2">
              <span className="min-w-0">
                <span className="font-medium">{tweak.name}</span>
                {to && tweak.costs.length > 0 && <span className="block text-xs text-muted-foreground">Costs: {tweak.costs.join(", ")}</span>}
              </span>
              <Badge variant={to ? "default" : "outline"} className="shrink-0 rounded-full">
                {to ? "Turn on" : "Turn off"}
              </Badge>
            </li>
          ))}
        </ul>
        <p className="text-sm text-muted-foreground">
          {s.reboot ? `${s.reboot} need${s.reboot === 1 ? "s" : ""} a restart to take effect. ` : ""}
          {s.costs.length ? `Together they cost: ${s.costs.join(", ")}.` : "No known costs."}
        </p>
        {s.expert > 0 && (
          <label className="flex items-start gap-2 rounded-xl border border-destructive/40 bg-destructive/10 p-3 text-sm">
            <Checkbox checked={expertOk} onCheckedChange={(v) => setExpertOk(v === true)} className="mt-0.5" />
            <span>
              <ShieldWarning className="mr-1 inline size-4 text-destructive" />
              I understand {s.expert} Expert tweak{s.expert === 1 ? "" : "s"} lower{s.expert === 1 ? "s" : ""} my PC's security or stability.
            </span>
          </label>
        )}
        <label className="flex items-center gap-2 text-sm">
          <Checkbox checked={measure} onCheckedChange={(v) => setMeasure(v === true)} />
          Measure before and after (about half a minute)
        </label>
        <AlertDialogFooter>
          <AlertDialogCancel className="rounded-full">Back</AlertDialogCancel>
          <AlertDialogAction className="rounded-full" disabled={s.expert > 0 && !expertOk} onClick={() => onApply(measure)}>
            Apply
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  )
}
