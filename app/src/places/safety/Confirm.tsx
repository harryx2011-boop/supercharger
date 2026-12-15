import type { ReactNode } from "react"
import { AlertDialog } from "radix-ui"
import { Button } from "@/ui/Button"

export type Ask = { title: string; body: string; confirm: string; destructive?: boolean; cancel?: string }

type FrameProps = {
  open: boolean
  /** Leave it out for a dialog that only its buttons can close. */
  onOpenChange?: (open: boolean) => void
  title: ReactNode
  description: ReactNode
  children?: ReactNode
  footer: ReactNode
}

/** The Ledger dialog: a flat popover surface over a plain dark scrim, no blur. */
export function DialogFrame({ open, onOpenChange, title, description, children, footer }: FrameProps) {
  return (
    <AlertDialog.Root open={open} onOpenChange={onOpenChange}>
      <AlertDialog.Portal>
        <AlertDialog.Overlay className="fixed inset-0 z-50 bg-black/60" />
        <AlertDialog.Content className="fixed top-1/2 left-1/2 z-50 flex w-[calc(100%-2rem)] max-w-lg -translate-x-1/2 -translate-y-1/2 flex-col gap-4 rounded-lg border border-line-hi bg-popover p-6 outline-none data-[state=open]:animate-in data-[state=open]:fade-in-0 data-[state=open]:zoom-in-95 duration-(--dur-fast)">
          <div className="flex flex-col gap-2">
            <AlertDialog.Title className="text-20 font-semibold">{title}</AlertDialog.Title>
            <AlertDialog.Description className="text-14 text-fg-2">{description}</AlertDialog.Description>
          </div>
          {children}
          <div className="flex justify-end gap-2 border-t border-border pt-4">{footer}</div>
        </AlertDialog.Content>
      </AlertDialog.Portal>
    </AlertDialog.Root>
  )
}

/** The "here is what this will change" step before a fix runs. `ask` null keeps it closed. */
export function ConfirmAsk({ ask, onCancel, onConfirm }: { ask: Ask | null; onCancel: () => void; onConfirm: () => void }) {
  return (
    <DialogFrame
      open={!!ask}
      onOpenChange={(v) => !v && onCancel()}
      title={ask?.title}
      description={ask?.body}
      footer={
        <>
          <AlertDialog.Cancel asChild>
            <Button>{ask?.cancel ?? "Leave it"}</Button>
          </AlertDialog.Cancel>
          <AlertDialog.Action asChild>
            <Button variant={ask?.destructive ? "outline" : "action"} className={ask?.destructive ? "text-destructive" : undefined} onClick={onConfirm}>
              {ask?.confirm}
            </Button>
          </AlertDialog.Action>
        </>
      }
    />
  )
}

export { AlertDialog }
