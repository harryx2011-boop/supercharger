import type { ReactNode } from "react"
import { AlertDialog } from "radix-ui"

type ModalProps = {
  open: boolean
  onOpenChange: (open: boolean) => void
  title: string
  description?: string
  /** The body between the sentence and the buttons. */
  children?: ReactNode
  /** The buttons, right-aligned. */
  actions: ReactNode
}

/** A centred question over the place: a radix alert dialog in Ledger colours, no blur. */
export function Modal({ open, onOpenChange, title, description, children, actions }: ModalProps) {
  return (
    <AlertDialog.Root open={open} onOpenChange={onOpenChange}>
      <AlertDialog.Portal>
        <AlertDialog.Overlay className="fixed inset-0 z-40 bg-background/80 motion-safe:data-[state=open]:animate-in motion-safe:data-[state=open]:fade-in-0 motion-safe:data-[state=open]:duration-(--dur-fast)" />
        <AlertDialog.Content className="fixed top-1/2 left-1/2 z-50 flex max-h-[80vh] w-[min(34rem,calc(100vw-3rem))] -translate-x-1/2 -translate-y-1/2 flex-col gap-4 rounded-lg border border-input bg-popover p-6 motion-safe:data-[state=open]:animate-in motion-safe:data-[state=open]:fade-in-0 motion-safe:data-[state=open]:duration-(--dur-fast)">
          <AlertDialog.Title className="text-20 font-semibold">{title}</AlertDialog.Title>
          {description ? (
            <AlertDialog.Description className="text-14 text-fg-2">{description}</AlertDialog.Description>
          ) : (
            <AlertDialog.Description className="sr-only">{title}</AlertDialog.Description>
          )}
          {children}
          <div className="flex justify-end gap-2">{actions}</div>
        </AlertDialog.Content>
      </AlertDialog.Portal>
    </AlertDialog.Root>
  )
}

/** Cancel and Action wrappers so a dialog's buttons close it the radix way. */
export const ModalCancel = AlertDialog.Cancel
export const ModalAction = AlertDialog.Action
