// The "here is what this will change" step before any fix runs (v0.3 Q96: suggest, then one
// click). shadcn alert-dialog; `ask` null keeps it closed.
import type { ReactNode } from "react"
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

export type Ask = { title: string; body: string; confirm: string; destructive?: boolean; cancel?: string }

export function ConfirmDialog({ ask, onCancel, onConfirm, children }: { ask: Ask | null; onCancel: () => void; onConfirm: () => void; children?: ReactNode }) {
  return (
    <AlertDialog open={!!ask} onOpenChange={(v) => !v && onCancel()}>
      <AlertDialogContent className="sm:max-w-lg">
        <AlertDialogHeader>
          <AlertDialogTitle>{ask?.title}</AlertDialogTitle>
          <AlertDialogDescription>{ask?.body}</AlertDialogDescription>
        </AlertDialogHeader>
        {children}
        <AlertDialogFooter>
          <AlertDialogCancel className="rounded-full">{ask?.cancel ?? "Leave it"}</AlertDialogCancel>
          <AlertDialogAction variant={ask?.destructive ? "destructive" : "default"} className="rounded-full" onClick={onConfirm}>
            {ask?.confirm}
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  )
}
