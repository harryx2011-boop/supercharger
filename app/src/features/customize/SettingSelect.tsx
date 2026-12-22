// A themed select for one setting: the current option on a button, the others in a menu.
import { CaretDown } from "@phosphor-icons/react"
import { Button } from "@/components/ui/button"
import { DropdownMenu, DropdownMenuContent, DropdownMenuRadioGroup, DropdownMenuRadioItem, DropdownMenuTrigger } from "@/components/ui/dropdown-menu"
import { optionLabel, type Setting } from "./customize"

type Props = { s: Setting; value: string | null; disabled: boolean; onChange: (state: string) => void }

export function SettingSelect({ s, value, disabled, onChange }: Props) {
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Button variant="outline" size="sm" className="rounded-full" disabled={disabled} aria-label={`${s.label}: ${optionLabel(s, value)}`}>
          {optionLabel(s, value)} <CaretDown />
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" className="w-56">
        <DropdownMenuRadioGroup value={value ?? ""} onValueChange={(v) => v !== value && onChange(v)}>
          {s.options.map((o) => (
            <DropdownMenuRadioItem key={o.id} value={o.id}>{o.label}</DropdownMenuRadioItem>
          ))}
        </DropdownMenuRadioGroup>
      </DropdownMenuContent>
    </DropdownMenu>
  )
}
