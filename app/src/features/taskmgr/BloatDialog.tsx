// The curated bloat list as one reviewed batch (plan 2026-11-09-v0.3, goal 13; Q20): each service,
// its startup type now and after, its tag and why. Safe ones start ticked. shadcn alert-dialog.
import { useEffect, useState } from "react"
import { ArrowRight } from "@phosphor-icons/react"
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
import { Checkbox } from "@/components/ui/checkbox"
import { StatusPill } from "@/components/ui/status-pill"
import { bloatChanges, defaultBloat, START, TAG, type Bloat, type StartType } from "./services"

type Props = { open: boolean; onOpenChange: (v: boolean) => void; bloat: Bloat[]; onApply: (changes: { name: string; startType: StartType }[]) => void }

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
    <AlertDialog open={open} onOpenChange={onOpenChange}>
      <AlertDialogContent className="sm:max-w-2xl">
        <AlertDialogHeader>
          <AlertDialogTitle>Services Windows runs that you likely never use</AlertDialogTitle>
          <AlertDialogDescription>Tick the ones to change. Windows asks for permission once for the batch, and the whole batch can be undone on the Safety page.</AlertDialogDescription>
        </AlertDialogHeader>
        {todo.length === 0 ? (
          <p className="text-sm text-muted-foreground">Every service on the list is already set the way it recommends.</p>
        ) : (
          <ul className="flex max-h-80 flex-col divide-y overflow-auto rounded-xl border text-sm">
            {todo.map((b) => (
              <li key={b.name}>
                <label className="flex items-start gap-3 px-3 py-2.5">
                  <Checkbox className="mt-0.5" checked={picked.has(b.name)} onCheckedChange={(v) => flip(b.name, v === true)} />
                  <span className="flex min-w-0 flex-1 flex-col gap-0.5">
                    <span className="flex flex-wrap items-center gap-2">
                      <span className="font-medium">{b.display}</span>
                      <StatusPill tone={b.tag === "safe" ? "ok" : b.tag === "caution" ? "warn" : "idle"} live={false}>{TAG[b.tag]}</StatusPill>
                    </span>
                    <span className="text-xs text-muted-foreground">{b.why}</span>
                  </span>
                  <span className="flex shrink-0 items-center gap-1 text-xs text-muted-foreground">
                    {START[b.startType]} <ArrowRight className="size-3" /> <span className="text-foreground">{START[b.recommended]}</span>
                  </span>
                </label>
              </li>
            ))}
          </ul>
        )}
        <AlertDialogFooter>
          <AlertDialogCancel className="rounded-full">Back</AlertDialogCancel>
          <AlertDialogAction className="rounded-full" disabled={!changes.length} onClick={() => onApply(changes)}>
            Change {changes.length} service{changes.length === 1 ? "" : "s"}
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  )
}
