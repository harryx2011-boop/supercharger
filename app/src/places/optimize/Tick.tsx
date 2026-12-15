import type { ReactNode } from "react"
import { Check } from "@phosphor-icons/react"
import { Checkbox } from "radix-ui"

type TickProps = {
  checked: boolean
  onChange: (next: boolean) => void
  children: ReactNode
}

/** A square tick box with its label: the one way Optimize asks a yes-or-no inside a bar or a dialog. */
export function Tick({ checked, onChange, children }: TickProps) {
  return (
    <label className="flex cursor-pointer items-center gap-2 text-14 text-fg-2">
      <Checkbox.Root
        checked={checked}
        onCheckedChange={(v) => onChange(v === true)}
        className="focus-ring hit-area flex size-4.5 shrink-0 items-center justify-center rounded-sm border border-line-ctl data-[state=checked]:border-primary data-[state=checked]:bg-primary"
      >
        <Checkbox.Indicator>
          <Check aria-hidden weight="bold" className="size-3 text-primary-foreground" />
        </Checkbox.Indicator>
      </Checkbox.Root>
      {children}
    </label>
  )
}
