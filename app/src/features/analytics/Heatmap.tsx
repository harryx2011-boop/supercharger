// LED heatmap: round cells on a CSS grid, white LEDs brighter as the value rises.
// Hand-built: shadcn/ui and the registries have no heatmap; recharts has none either.
// Shading comes from analytics-data.ts (F10); this file only draws and reports hovers.
import { useState } from "react"
import { cn } from "@/lib/utils"
import type { Cell, HeatRow } from "./analytics-data"

// Five steps of one neutral ramp, so yellow stays for actions (index.css concept). The lowest
// step stays at 26% so a low reading never looks like the hollow no-data ring.
const STEPS = [26, 42, 58, 74, 90]
const step = (shade: number) => STEPS[Math.min(STEPS.length - 1, Math.floor(shade * STEPS.length))]

type HeatmapProps = {
  /** Names the whole grid for screen readers, e.g. "RAM by hour, past 7 days". */
  label: string
  rows: HeatRow[]
  /** Column captions; empty strings leave a column unlabelled. */
  cols: string[]
  /** Reads one cell for its label and the hover line, e.g. "Tue 14:00 · 62%". */
  describe: (row: HeatRow, cell: Cell, col: number) => string
  /** What low and high mean, under the grid. */
  low: string
  high: string
  className?: string
}

export function Heatmap({ label, rows, cols, describe, low, high, className }: HeatmapProps) {
  const [hover, setHover] = useState<string | null>(null)
  return (
    <div className={cn("flex flex-col gap-3", className)}>
      <div
        role="group"
        aria-label={label}
        className="grid items-center gap-[3px]"
        style={{ gridTemplateColumns: `4.5rem repeat(${cols.length}, minmax(0, 1fr))` }}
        onMouseLeave={() => setHover(null)}
      >
        {rows.map((r) => [
          <span key={r.label} className="truncate pr-2 text-xs text-muted-foreground">{r.label}</span>,
          ...r.cells.map((c, i) => {
            const text = describe(r, c, i)
            return (
              <span
                key={`${r.label}-${i}`}
                role="img"
                aria-label={text}
                onMouseEnter={() => setHover(text)}
                className={cn("aspect-square w-full max-w-4 justify-self-center rounded-full", c.shade === null && "ring-1 ring-foreground/10 ring-inset")}
                style={c.shade === null ? undefined : { background: `color-mix(in oklch, var(--foreground) ${step(c.shade)}%, transparent)` }}
              />
            )
          }),
        ])}
        <span />
        {cols.map((c, i) => (
          <span key={i} className="tabular text-center text-[10px] text-muted-foreground">{c}</span>
        ))}
      </div>
      <div className="flex flex-wrap items-center gap-x-4 gap-y-1 text-xs text-muted-foreground">
        <span className="flex items-center gap-1.5">
          {low}
          {STEPS.map((s) => (
            <span key={s} className="size-2.5 rounded-full" style={{ background: `color-mix(in oklch, var(--foreground) ${s}%, transparent)` }} />
          ))}
          {high}
        </span>
        <span className="flex items-center gap-1.5">
          <span className="size-2.5 rounded-full ring-1 ring-foreground/15 ring-inset" /> No data
        </span>
        <span className="tabular ml-auto min-h-4 text-foreground">{hover ?? ""}</span>
      </div>
    </div>
  )
}
