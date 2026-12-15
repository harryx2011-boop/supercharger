import { cn } from "@/lib/utils"

type RiskOption = { id: string; label: string }

type RiskFilterProps = {
  /** The callers decide the options: Any risk, Low, Medium, and High only while Expert is on. */
  options: RiskOption[]
  value: string
  onChange: (id: string) => void
  /** The accessible name of the group. */
  label?: string
}

/** A button group where the chosen option is pressed; one border, square corners. */
export function RiskFilter({ options, value, onChange, label = "Risk" }: RiskFilterProps) {
  return (
    <div role="group" aria-label={label} className="inline-flex h-9 shrink-0 overflow-hidden rounded-sm border border-input">
      {options.map((o) => (
        <button
          key={o.id}
          type="button"
          aria-pressed={o.id === value}
          onClick={() => onChange(o.id)}
          className={cn(
            "focus-ring h-full px-3 text-14 font-medium transition-colors duration-(--dur-fast) ease-(--ease-out)",
            o.id === value ? "bg-hover-hi text-foreground" : "text-muted-foreground hover:text-foreground",
          )}
        >
          {o.label}
        </button>
      ))}
    </div>
  )
}
