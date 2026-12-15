// Charts shared by the screens. The composition bar is the plan's memory hero (Q29):
// apps / cache / free, with cache draining into free on Optimize.
import { Area, AreaChart, YAxis } from "recharts"
import type { AxisDomain } from "recharts/types/util/types"
import { ChartContainer, ChartTooltip, ChartTooltipContent, type ChartConfig } from "@/components/ui/chart"
import { cn } from "@/lib/utils"
export type Split = { appsGb: number; cacheGb: number; freeGb: number }

export const gb = (v: number) => `${v.toFixed(1)} GB`

const ease = "transition-[flex-grow] duration-700 ease-[cubic-bezier(0.22,1,0.36,1)]"

export function CompositionBar({ s, className }: { s: Split; className?: string }) {
  const parts = [
    { key: "Apps", v: s.appsGb, cls: "bg-foreground/85" },
    { key: "Cache", v: s.cacheGb, cls: "bg-muted-foreground/45" },
    { key: "Free", v: s.freeGb, cls: "bg-primary" },
  ]
  return (
    <div className={className}>
      <div className="flex h-full gap-1 overflow-hidden rounded-full">
        {parts.map((p) => (
          <div key={p.key} className={cn("min-w-1 rounded-full", ease, p.cls)} style={{ flexGrow: p.v }} />
        ))}
      </div>
    </div>
  )
}

export function Legend({ s }: { s: Split }) {
  const rows = [
    { key: "Apps", v: s.appsGb, dot: "bg-foreground/85" },
    { key: "Cache", v: s.cacheGb, dot: "bg-muted-foreground/45" },
    { key: "Free", v: s.freeGb, dot: "bg-primary" },
  ]
  return (
    <dl className="flex flex-wrap gap-x-6 gap-y-1 text-sm">
      {rows.map((r) => (
        <div key={r.key} className="flex items-center gap-2">
          <span className={cn("size-2 rounded-full", r.dot)} />
          <dt className="text-muted-foreground">{r.key}</dt>
          <dd className="tabular font-medium">{gb(r.v)}</dd>
        </div>
      ))}
    </dl>
  )
}

type SparkProps = {
  data: number[]
  color?: string
  className?: string
  /** Y range; percentages by default. */
  domain?: AxisDomain
  /** Name a hover tooltip shows the value under (no tooltip without it). */
  label?: string
}

export function Spark({ data, color = "var(--chart-1)", className, domain = [0, 100], label }: SparkProps) {
  const config = { v: { label: label ?? "Value", color } } satisfies ChartConfig
  const id = `g${color.replace(/[^a-z0-9]/gi, "")}`
  return (
    <ChartContainer config={config} className={cn("aspect-auto w-full", className)}>
      <AreaChart data={data.map((v, i) => ({ i, v }))} margin={{ top: 2, bottom: 0, left: 0, right: 0 }}>
        <defs>
          <linearGradient id={id} x1="0" y1="0" x2="0" y2="1">
            <stop offset="0%" stopColor={color} stopOpacity={0.35} />
            <stop offset="100%" stopColor={color} stopOpacity={0} />
          </linearGradient>
        </defs>
        <YAxis hide domain={domain} />
        {label && <ChartTooltip cursor={{ stroke: "var(--border)" }} content={<ChartTooltipContent hideLabel indicator="line" />} />}
        <Area dataKey="v" type="monotone" stroke={color} strokeWidth={1.5} fill={`url(#${id})`} isAnimationActive={false} />
      </AreaChart>
    </ChartContainer>
  )
}
