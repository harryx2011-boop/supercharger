import type { ReactNode } from "react"
import { cn } from "@/lib/utils"
import { Switch } from "@/ui/Switch"
import type { RowView } from "./applyBar"

type RowControlProps = {
  view: RowView
  /** The accessible name: what the switch changes. */
  label: string
  onChange: (on: boolean) => void
  /** Locked while an apply runs. */
  busy: boolean
  /** Replaces the word and the switch, for a setting with more than two options. */
  custom?: ReactNode
  /** Drawn before the word, for a column that moves into the row on narrow windows. */
  lead?: ReactNode
}

/** The right edge of a row: the state word in a fixed column, then the switch. The word stays beside the switch so state never rests on colour alone. */
export function RowControl({ view, label, onChange, busy, custom, lead }: RowControlProps) {
  if (custom) return <>{custom}</>
  return (
    <>
      {lead}
      <span
        className={cn(
          "w-28 text-right text-14 whitespace-nowrap",
          view.pending ? "text-primary" : view.checked ? "text-foreground" : "text-muted-foreground",
        )}
      >
        {view.word}
      </span>
      <Switch checked={view.checked} onCheckedChange={onChange} label={label} pending={view.pending} disabled={busy || view.locked} />
    </>
  )
}
