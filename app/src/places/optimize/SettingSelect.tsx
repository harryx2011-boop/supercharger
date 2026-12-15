import { CaretDown } from "@phosphor-icons/react"
import { DropdownMenu } from "radix-ui"
import { optionLabel, type Setting } from "@/features/customize/customize"
import { cn } from "@/lib/utils"

type SettingSelectProps = {
  s: Setting
  /** The option shown: the queued one, else the saved one. */
  value: string | null
  pending: boolean
  disabled: boolean
  onChange: (state: string) => void
}

/** The control of a setting with more than two options: the current one on a button, the others in a menu. */
export function SettingSelect({ s, value, pending, disabled, onChange }: SettingSelectProps) {
  return (
    <DropdownMenu.Root>
      <DropdownMenu.Trigger
        disabled={disabled}
        aria-label={`${s.label}: ${optionLabel(s, value)}${pending ? ", will change" : ""}`}
        className={cn(
          "press focus-ring hit-area inline-flex h-9 w-41 items-center justify-between gap-2 rounded-sm border px-3 text-14 font-medium transition-colors duration-(--dur-fast) ease-(--ease-out) hover:bg-hover-hi disabled:cursor-not-allowed disabled:opacity-50",
          pending ? "border-primary text-primary" : "border-line-ctl text-foreground",
        )}
      >
        {optionLabel(s, value)}
        <CaretDown aria-hidden className="size-3.5" />
      </DropdownMenu.Trigger>
      <DropdownMenu.Portal>
        <DropdownMenu.Content align="end" sideOffset={4} className="z-50 min-w-56 rounded-sm border border-input bg-popover p-1">
          <DropdownMenu.RadioGroup value={value ?? ""} onValueChange={(v) => v !== value && onChange(v)}>
            {s.options.map((o) => (
              <DropdownMenu.RadioItem
                key={o.id}
                value={o.id}
                className="flex h-9 cursor-pointer items-center rounded-sm px-3 text-14 outline-none data-[highlighted]:bg-hover-hi data-[state=checked]:text-primary"
              >
                {o.label}
              </DropdownMenu.RadioItem>
            ))}
          </DropdownMenu.RadioGroup>
        </DropdownMenu.Content>
      </DropdownMenu.Portal>
    </DropdownMenu.Root>
  )
}
