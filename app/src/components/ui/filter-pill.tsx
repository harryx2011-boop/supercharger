import type * as React from "react"
import { Check } from "@phosphor-icons/react"

import { Toggle } from "@/components/ui/toggle"
import { cn } from "@/lib/utils"

type FilterPillProps = React.ComponentProps<typeof Toggle> & {
  /** Number of matches, shown after the label. */
  count?: number
}

function FilterPill({ className, children, count, ...props }: FilterPillProps) {
  return (
    <Toggle
      variant="outline"
      size="sm"
      data-slot="filter-pill"
      className={cn(
        "group/filter-pill h-7 gap-1 rounded-full px-3 font-normal",
        "data-[state=on]:border-primary/40 data-[state=on]:bg-primary/10 data-[state=on]:text-foreground",
        className,
      )}
      {...props}
    >
      <Check className="hidden size-3.5 group-data-[state=on]/filter-pill:block" aria-hidden />
      {children}
      {count !== undefined && <span className="text-muted-foreground tabular-nums">{count}</span>}
    </Toggle>
  )
}

function FilterPillGroup({ className, ...props }: React.ComponentProps<"div">) {
  return <div role="group" data-slot="filter-pill-group" className={cn("flex flex-wrap gap-1.5", className)} {...props} />
}

export { FilterPill, FilterPillGroup }
