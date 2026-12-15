import { cn } from "@/lib/utils"

type RangeProps = { value: number; min: number; max: number; step: number; onChange: (v: number) => void; label: string; className?: string }

/** A native range input in the accent colour: arrow keys, Home and End come with it. */
export function Range({ value, min, max, step, onChange, label, className }: RangeProps) {
  return (
    <input
      type="range"
      aria-label={label}
      value={value}
      min={min}
      max={max}
      step={step}
      onChange={(e) => onChange(Number(e.target.value))}
      className={cn("focus-ring h-6 w-full cursor-pointer accent-foreground", className)}
    />
  )
}
