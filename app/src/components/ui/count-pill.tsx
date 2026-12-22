import type * as React from "react"

import { Badge } from "@/components/ui/badge"
import { cn } from "@/lib/utils"

type CountPillProps = Omit<React.ComponentProps<typeof Badge>, "children"> & {
  count: number
  /** Show 99+ above this. */
  max?: number
  showZero?: boolean
}

function CountPill({ count, max = 99, showZero = false, variant = "secondary", className, ...props }: CountPillProps) {
  if (count === 0 && !showZero) return null
  return (
    <Badge
      variant={variant}
      data-slot="count-pill"
      className={cn("h-5 min-w-5 justify-center rounded-full px-1.5 tabular-nums", className)}
      {...props}
    >
      {count > max ? `${max}+` : count}
    </Badge>
  )
}

export { CountPill }
