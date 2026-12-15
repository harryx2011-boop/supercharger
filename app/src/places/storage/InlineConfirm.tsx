// The "here is what this will do" step for a list action, drawn as a ruled strip above the list
// instead of a dialog: what will happen, then Confirm or Leave it. Nothing runs before Confirm.
import type { ReactNode } from "react"
import { Button } from "@/ui/Button"

type Props = {
  title: ReactNode
  body: ReactNode
  confirm: string
  cancel?: string
  onConfirm: () => void
  onCancel: () => void
}

export function InlineConfirm({ title, body, confirm, cancel = "Leave it", onConfirm, onCancel }: Props) {
  return (
    <div role="group" aria-label="Confirm" className="flex items-center justify-between gap-6 border-b border-border bg-card px-3 py-3">
      <div className="min-w-0">
        <p className="text-16 font-semibold break-words">{title}</p>
        <p className="text-14 text-muted-foreground">{body}</p>
      </div>
      <div className="flex shrink-0 items-center gap-2">
        <Button variant="text" onClick={onCancel}>
          {cancel}
        </Button>
        <Button onClick={onConfirm}>{confirm}</Button>
      </div>
    </div>
  )
}
