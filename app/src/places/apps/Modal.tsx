import type { ReactNode } from "react"
import { AlertDialog } from "radix-ui"
import { cn } from "@/lib/utils"

type ModalProps = {
  open: boolean
  onOpenChange: (open: boolean) => void
  title: string
  /** The one sentence under the title; Radix needs it for screen readers. */
  description: string
  wide?: boolean
  /** The body between the sentence and the buttons. */
  children?: ReactNode
  /** The buttons, laid out at the right. */
  footer: ReactNode
}

/** A centred dialog in the Ledger look: raised ground, one hairline, no blur. Escape closes it. */
export function Modal({ open, onOpenChange, title, description, wide, children, footer }: ModalProps) {
  return (
    <AlertDialog.Root open={open} onOpenChange={onOpenChange}>
      <AlertDialog.Portal>
        <AlertDialog.Overlay className="fixed inset-0 z-50 bg-background/80 data-[state=open]:animate-in data-[state=open]:fade-in-0" />
        <AlertDialog.Content
          className={cn(
            "fixed top-1/2 left-1/2 z-50 flex max-h-[85vh] w-[calc(100%-2rem)] -translate-x-1/2 -translate-y-1/2 flex-col gap-5 rounded-lg border border-line-hi bg-popover p-6 data-[state=open]:animate-in data-[state=open]:fade-in-0 data-[state=open]:zoom-in-95",
            wide ? "max-w-2xl" : "max-w-lg",
          )}
        >
          <div className="flex flex-col gap-1.5">
            <AlertDialog.Title className="text-20 font-semibold">{title}</AlertDialog.Title>
            <AlertDialog.Description className="text-14 text-fg-2">{description}</AlertDialog.Description>
          </div>
          {children}
          <div className="flex items-center justify-end gap-2">{footer}</div>
        </AlertDialog.Content>
      </AlertDialog.Portal>
    </AlertDialog.Root>
  )
}
