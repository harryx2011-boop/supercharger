import type { ReactNode } from "react"
import { Button } from "./Button"

type NoticeProps = {
  /** error is announced at once (role alert); empty is a polite status. */
  kind: "error" | "empty"
  message: ReactNode
  /** At most one button: Retry for an error, Clear search for an empty list. */
  action?: { label: string; onClick: () => void }
}

/** A one-line message in a ruled row-height line, with at most one action. */
export function Notice({ kind, message, action }: NoticeProps) {
  return (
    <div
      role={kind === "error" ? "alert" : "status"}
      className="flex min-h-18 items-center justify-between gap-4 border-b border-border px-3 py-2.5 text-14 text-fg-2"
    >
      <p className="min-w-0">{message}</p>
      {action && <Button onClick={action.onClick}>{action.label}</Button>}
    </div>
  )
}
