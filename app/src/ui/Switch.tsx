import { Switch as SwitchPrimitive } from "radix-ui"
import { cn } from "@/lib/utils"

type SwitchProps = {
  checked: boolean
  onCheckedChange: (next: boolean) => void
  /** The accessible name: the name of the thing it switches. */
  label: string
  /** A queued change that is not applied yet: drawn as a yellow outline. */
  pending?: boolean
  disabled?: boolean
  className?: string
}

/** The Ledger On/Off control: 40 x 22, square-cornered. On is yellow, a queued change is outlined yellow. */
export function Switch({ checked, onCheckedChange, label, pending, disabled, className }: SwitchProps) {
  return (
    <SwitchPrimitive.Root
      checked={checked}
      onCheckedChange={onCheckedChange}
      disabled={disabled}
      aria-label={label}
      data-pending={pending || undefined}
      className={cn(
        "hit-area focus-ring relative h-5.5 w-10 shrink-0 rounded-sm border transition-colors duration-(--dur-fast) ease-(--ease-out) disabled:cursor-not-allowed disabled:opacity-50",
        pending ? "border-primary bg-transparent" : checked ? "border-primary bg-primary" : "border-line-ctl bg-transparent",
        className,
      )}
    >
      <SwitchPrimitive.Thumb
        className={cn(
          "pointer-events-none absolute top-1 left-1 block size-3 rounded-xs transition-[transform,background-color] duration-(--dur-fast) ease-(--ease-out)",
          checked ? "translate-x-4.5" : "translate-x-0",
          pending ? "bg-primary" : checked ? "bg-primary-foreground" : "bg-muted-foreground",
        )}
      />
    </SwitchPrimitive.Root>
  )
}
