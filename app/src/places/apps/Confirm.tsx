import { AlertDialog } from "radix-ui"
import { cn } from "@/lib/utils"
import { Button } from "@/ui/Button"
import { Modal } from "./Modal"

export type Ask = { title: string; body: string; confirm: string; cancel?: string; destructive?: boolean }

type ConfirmProps = { ask: Ask | null; onCancel: () => void; onConfirm: () => void }

/** "Here is what this will change", before anything runs. A destructive confirm is outlined in red, never yellow. */
export function Confirm({ ask, onCancel, onConfirm }: ConfirmProps) {
  return (
    <Modal
      open={!!ask}
      onOpenChange={(open) => !open && onCancel()}
      title={ask?.title ?? ""}
      description={ask?.body ?? ""}
      footer={
        <>
          <AlertDialog.Cancel asChild>
            <Button variant="text">{ask?.cancel ?? "Leave it"}</Button>
          </AlertDialog.Cancel>
          <AlertDialog.Action asChild>
            <Button variant={ask?.destructive ? "outline" : "action"} className={cn(ask?.destructive && "border-destructive text-destructive")} onClick={onConfirm}>
              {ask?.confirm}
            </Button>
          </AlertDialog.Action>
        </>
      }
    />
  )
}
