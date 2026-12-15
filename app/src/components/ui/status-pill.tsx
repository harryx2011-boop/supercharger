import type * as React from "react"
import { cva, type VariantProps } from "class-variance-authority"

import { Badge } from "@/components/ui/badge"
import { cn } from "@/lib/utils"

const dotVariants = cva("relative inline-flex size-1.5 shrink-0 rounded-full", {
  variants: {
    tone: {
      idle: "bg-muted-foreground/60",
      busy: "bg-primary",
      ok: "bg-[var(--status-ok,oklch(0.72_0.17_150))]",
      warn: "bg-[var(--status-warn,oklch(0.8_0.16_80))]",
      error: "bg-destructive",
    },
  },
  defaultVariants: { tone: "idle" },
})

type StatusPillProps = React.ComponentProps<typeof Badge> &
  VariantProps<typeof dotVariants> & {
    /** Pulse the dot while the state is live. Defaults to true for busy. */
    live?: boolean
  }

function StatusPill({ tone = "idle", live, className, children, ...props }: StatusPillProps) {
  const pulsing = live ?? tone === "busy"
  return (
    <Badge
      variant="outline"
      data-slot="status-pill"
      data-tone={tone}
      className={cn("gap-1.5 rounded-full pl-2 font-normal text-foreground", className)}
      {...props}
    >
      <span className="relative inline-flex" aria-hidden>
        {pulsing && (
          <span className={cn(dotVariants({ tone }), "absolute opacity-60 motion-safe:animate-ping")} />
        )}
        <span className={dotVariants({ tone })} />
      </span>
      {children}
    </Badge>
  )
}

export { StatusPill, dotVariants as statusDotVariants }
