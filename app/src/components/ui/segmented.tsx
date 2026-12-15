import * as React from "react"
import { motion, useReducedMotion } from "motion/react"

import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group"
import { cn } from "@/lib/utils"

type SegmentedOption = { value: string; label: React.ReactNode; "aria-label"?: string }

type SegmentedProps = {
  options: SegmentedOption[]
  value: string
  onValueChange: (value: string) => void
  size?: "sm" | "default"
  className?: string
  "aria-label": string
}

function Segmented({ options, value, onValueChange, size = "default", className, ...rest }: SegmentedProps) {
  const id = React.useId()
  const reduced = useReducedMotion()
  return (
    <ToggleGroup
      type="single"
      value={value}
      // Radix sends "" when the active item is clicked again; a segmented control always keeps one.
      onValueChange={v => v && onValueChange(v)}
      aria-label={rest["aria-label"]}
      data-slot="segmented"
      className={cn("inline-flex rounded-full bg-muted p-0.5", className)}
    >
      {options.map(o => (
        <ToggleGroupItem
          key={o.value}
          value={o.value}
          aria-label={o["aria-label"]}
          className={cn(
            "relative rounded-full! border-0 bg-transparent! px-3 font-normal text-muted-foreground shadow-none",
            "data-[state=on]:text-foreground hover:text-foreground",
            size === "sm" ? "h-6 text-xs" : "h-7 text-sm",
          )}
        >
          {o.value === value && (
            <motion.span
              layoutId={`${id}-thumb`}
              transition={reduced ? { duration: 0 } : { type: "spring", bounce: 0.15, duration: 0.35 }}
              className="absolute inset-0 rounded-full bg-background shadow-sm ring-1 ring-border"
              aria-hidden
            />
          )}
          <span className="relative z-10 inline-flex items-center gap-1.5">{o.label}</span>
        </ToggleGroupItem>
      ))}
    </ToggleGroup>
  )
}

export { Segmented, type SegmentedOption }
