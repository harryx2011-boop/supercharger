// The LED dot-grid bolt and the dot meter: Supercharger's identity motif (plan Q63).
// Hand-built: no shadcn or registry part draws a dot matrix; the grid itself is dot-bolt-grid.ts.
import { cn } from "@/lib/utils"
import { boltDots, meterLit } from "./dot-bolt-grid"

type DotBoltProps = {
  size?: number
  /** Light the dots top to bottom in a loop (loading states). Off under reduced motion. */
  charging?: boolean
  /** Accessible name; without it the mark is decorative. */
  title?: string
  className?: string
}

export function DotBolt({ size = 32, charging, title, className }: DotBoltProps) {
  const dots = boltDots(size)
  let order = 0
  return (
    <svg
      width={size}
      height={size}
      viewBox={`0 0 ${size} ${size}`}
      role={title ? "img" : undefined}
      aria-hidden={title ? undefined : true}
      className={cn("shrink-0 text-foreground", className)}
    >
      {title && <title>{title}</title>}
      {dots.map((d) => (
        <circle
          key={`${d.col}-${d.row}`}
          cx={d.cx}
          cy={d.cy}
          r={d.r}
          fill={d.lit ? "var(--primary)" : "currentColor"}
          opacity={d.lit ? 1 : 0.12}
          className={d.lit && charging ? "dot-charge" : undefined}
          style={d.lit && charging ? { animationDelay: `${order++ * 60}ms` } : undefined}
        />
      ))}
    </svg>
  )
}

/** A row of LED dots lit in proportion to value / max. The number beside it carries the value. */
export function DotMeter({ value, max = 100, dots = 12, className }: { value: number | null; max?: number; dots?: number; className?: string }) {
  const lit = meterLit(value ?? NaN, max, dots)
  return (
    <div className={cn("flex gap-1", className)} aria-hidden>
      {Array.from({ length: dots }, (_, i) => (
        <span key={i} className={cn("size-1.5 rounded-full", i < lit ? "bg-foreground/85" : "bg-foreground/12")} />
      ))}
    </div>
  )
}

/** Full-area loading state: the bolt charging, with one plain line. */
export function Charging({ label = "Reading your PC" }: { label?: string }) {
  return (
    <div className="flex flex-col items-center gap-4 py-24 text-sm text-muted-foreground" role="status">
      <DotBolt size={72} charging />
      {label}
    </div>
  )
}
