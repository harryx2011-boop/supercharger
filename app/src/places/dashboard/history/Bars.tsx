// History bar graphs on the shadcn chart part (recharts): thin bars, recessive axes, a tooltip on every bar.
import { Area, AreaChart, Bar, BarChart, CartesianGrid, XAxis, YAxis } from "recharts"
import { ChartContainer, ChartTooltip, ChartTooltipContent, type ChartConfig } from "@/components/ui/chart"
import { coreBars } from "@/features/analytics/analytics-data"

const axis = { tickLine: false, axisLine: false, tick: { fontSize: 12 } } as const

/** One bar per logical core, right now. */
export function CoreBars({ cores }: { cores: number[] }) {
  const config = { pct: { label: "Load", color: "var(--chart-4)" } } satisfies ChartConfig
  return (
    <ChartContainer config={config} className="aspect-auto h-56 w-full" role="img" aria-label={`CPU load on ${cores.length} logical cores, right now`}>
      <BarChart data={coreBars(cores)} margin={{ left: 4, right: 0, top: 12, bottom: 0 }} barCategoryGap={2}>
        <CartesianGrid vertical={false} strokeOpacity={0.5} />
        <XAxis dataKey="core" {...axis} interval={cores.length > 24 ? 3 : 0} />
        <YAxis domain={[0, 100]} ticks={[0, 50, 100]} width={36} {...axis} tickFormatter={(v) => `${v}%`} />
        <ChartTooltip cursor={false} content={<ChartTooltipContent labelFormatter={(l) => `Core ${l}`} formatter={(v) => `${Math.round(Number(v))}%`} hideIndicator />} />
        <Bar dataKey="pct" fill="var(--color-pct)" radius={[2, 2, 0, 0]} isAnimationActive={false} />
      </BarChart>
    </ChartContainer>
  )
}

/** The last 24 hours, one point per clock hour, drawn as a line over a faint fill. */
export function HourBars({ bars, color, unit }: { bars: { hour: string; value: number | null }[]; color: string; unit: string }) {
  const config = { value: { label: "Average", color } } satisfies ChartConfig
  return (
    <ChartContainer config={config} className="aspect-auto h-56 w-full" role="img" aria-label="Hourly average, last 24 hours">
      <AreaChart data={bars} margin={{ left: 0, right: 8, top: 8, bottom: 0 }}>
        <CartesianGrid vertical={false} strokeOpacity={0.5} />
        <XAxis dataKey="hour" {...axis} interval={5} />
        <YAxis width={40} {...axis} tickFormatter={(v) => `${Math.round(v)}`} />
        <ChartTooltip cursor={{ strokeOpacity: 0.3 }} content={<ChartTooltipContent formatter={(v) => `${Number(v).toFixed(unit === "%" ? 0 : 1)}${unit}`} hideIndicator />} />
        <Area dataKey="value" type="monotone" stroke="var(--color-value)" strokeWidth={1.75} fill="var(--color-value)" fillOpacity={0.14} connectNulls isAnimationActive={false} />
      </AreaChart>
    </ChartContainer>
  )
}
