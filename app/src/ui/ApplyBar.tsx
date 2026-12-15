import type { ReactNode } from "react"
import { cn } from "@/lib/utils"

type ApplyBarProps = {
  /** Slid in while true; slid away and inert while false. */
  open: boolean
  /** Names the region for screen readers; change it where a second bar shares a screen. */
  label?: string
  className?: string
  /** The sentence and the buttons; the frame lays them out in one row, text first. */
  children: ReactNode
}

/** The frame of the bar that applies queued changes. Absolutely placed against the shell main element, so render it anywhere inside a place. */
export function ApplyBar({ open, label = "Pending changes", className, children }: ApplyBarProps) {
  return (
    <div
      role="region"
      aria-label={label}
      aria-live="polite"
      data-open={open}
      inert={!open}
      className={cn(
        "apply-bar absolute inset-x-6 bottom-4 z-10 flex items-center justify-between gap-4 rounded-lg border border-input bg-popover px-4 py-3",
        className,
      )}
    >
      {children}
    </div>
  )
}
