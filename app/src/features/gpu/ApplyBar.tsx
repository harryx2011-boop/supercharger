// An Apply button with its plain-words note: the UAC prompt before, the read-back after.
// In a plain browser the button is off and says where Apply works.
import { Button } from "@/components/ui/button"
import { cn } from "@/lib/utils"
import { useApply, type ApplyAction } from "./apply"

type ApplyBarProps = {
  /** Builds the action at click time, from the panel's current values. */
  action: () => ApplyAction
  label?: string
  variant?: "default" | "outline"
  disabled?: boolean
  /** Runs after the card confirms the change (re-read the curve, clear edits). */
  onApplied?: () => void
  className?: string
}

export function ApplyBar({ action, label = "Apply", variant = "default", disabled, onApplied, className }: ApplyBarProps) {
  const { can, busy, result, apply } = useApply(onApplied)
  const note = !can
    ? "Works in the Supercharger window."
    : result
      ? result.text
      : "Windows will ask for permission each time you apply."
  return (
    <div className={cn("flex flex-wrap items-center gap-3", className)}>
      <Button variant={variant} className="rounded-full" disabled={!can || busy || disabled} onClick={() => apply(action())}>
        {busy ? "Applying…" : label}
      </Button>
      <span className={cn("max-w-md text-xs", result && !result.ok ? "text-destructive" : result ? "text-foreground" : "text-muted-foreground")}>{note}</span>
    </div>
  )
}
