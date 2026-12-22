// Analytics bar graphs on the shadcn chart part (recharts). Marks follow the dataviz rules:
// thin bars, 4 px rounded data ends, recessive axes, a tooltip on every bar.
import { Bar, BarChart, CartesianGrid, LabelList, XAxis, YAxis } from "recharts"
import { ChartContainer, ChartLegend, ChartLegendContent, ChartTooltip, ChartTooltipContent, type ChartConfig } from "@/components/ui/chart"
import { coreBars, diskBars, topApps } from "./analytics-data"

const axis = { tickLine: false, axisLine: false, tick: { fontSize: 11 } } as const

export function TopAppsBars({ apps }: { apps: ReturnType<typeof topApps> }) {
  const config = { gb: { label: "Memory", color: "var(--foreground)" } } satisfies ChartConfig
  return (
    <ChartContainer config={config} className="aspect-auto w-full" style={{ height: apps.length * 30 + 8 }}>
      <BarChart data={apps} layout="vertical" margin={{ left: 0, right: 56, top: 0, bottom: 0 }} barCategoryGap={6}>
        <YAxis type="category" dataKey="name" width={96} {...axis} />
        <XAxis type="number" hide domain={[0, "dataMax"]} />
        <ChartTooltip cursor={false} content={<ChartTooltipContent hideIndicator formatter={(v) => `${Number(v).toFixed(1)} GB`} />} />
        <Bar dataKey="gb" fill="var(--color-gb)" fillOpacity={0.85} radius={[0, 4, 4, 0]} isAnimationActive={false}>
          <LabelList dataKey="gb" position="right" className="fill-muted-foreground tabular" fontSize={11} formatter={(v) => `${Number(v).toFixed(1)} GB`} />
        </Bar>
      </BarChart>
    </ChartContainer>
  )
}

export function CoreBars({ cores }: { cores: number[] }) {
  const config = { pct: { label: "Load", color: "var(--chart-4)" } } satisfies ChartConfig
  return (
    <ChartContainer config={config} className="aspect-auto h-72 w-full">
      <BarChart data={coreBars(cores)} margin={{ left: 4, right: 0, top: 12, bottom: 0 }} barCategoryGap={2}>
        <CartesianGrid vertical={false} strokeOpacity={0.5} />
        <XAxis dataKey="core" {...axis} interval={cores.length > 24 ? 3 : 0} />
        <YAxis domain={[0, 100]} ticks={[0, 50, 100]} width={36} {...axis} tickFormatter={(v) => `${v}%`} />
        <ChartTooltip cursor={false} content={<ChartTooltipContent labelFormatter={(l) => `Core ${l}`} formatter={(v) => `${Math.round(Number(v))}%`} hideIndicator />} />
        <Bar dataKey="pct" fill="var(--color-pct)" radius={[4, 4, 0, 0]} isAnimationActive={false} />
      </BarChart>
    </ChartContainer>
  )
}

export function DiskBars({ disks }: { disks: ReturnType<typeof diskBars> }) {
  const config = {
    used: { label: "Used", color: "var(--foreground)" },
    free: { label: "Free", color: "var(--muted-foreground)" },
  } satisfies ChartConfig
  return (
    <ChartContainer config={config} className="aspect-auto w-full" style={{ height: disks.length * 44 + 40 }}>
      <BarChart data={disks} layout="vertical" margin={{ left: 0, right: 8, top: 0, bottom: 0 }} barCategoryGap={10}>
        <YAxis type="category" dataKey="drive" width={96} {...axis} />
        <XAxis type="number" hide />
        <ChartTooltip cursor={false} content={<ChartTooltipContent formatter={(v, n) => `${config[n as keyof typeof config].label} ${Math.round(Number(v))} GB`} />} />
        <ChartLegend content={<ChartLegendContent />} />
        {/* 2 px surface gap between the two segments (dataviz spacer rule). */}
        <Bar dataKey="used" stackId="d" fill="var(--color-used)" fillOpacity={0.85} stroke="var(--card)" strokeWidth={2} radius={[4, 0, 0, 4]} isAnimationActive={false} />
        <Bar dataKey="free" stackId="d" fill="var(--color-free)" fillOpacity={0.35} stroke="var(--card)" strokeWidth={2} radius={[0, 4, 4, 0]} isAnimationActive={false} />
      </BarChart>
    </ChartContainer>
  )
}

export function HourBars({ bars, color, unit }: { bars: { hour: string; value: number | null }[]; color: string; unit: string }) {
  const config = { value: { label: "Average", color } } satisfies ChartConfig
  return (
    <ChartContainer config={config} className="aspect-auto h-56 w-full">
      <BarChart data={bars} margin={{ left: 0, right: 0, top: 8, bottom: 0 }} barCategoryGap={2}>
        <CartesianGrid vertical={false} strokeOpacity={0.5} />
        <XAxis dataKey="hour" {...axis} interval={5} />
        <YAxis width={40} {...axis} tickFormatter={(v) => `${Math.round(v)}`} />
        <ChartTooltip cursor={false} content={<ChartTooltipContent formatter={(v) => `${Number(v).toFixed(unit === "%" ? 0 : 1)}${unit}`} hideIndicator />} />
        <Bar dataKey="value" fill="var(--color-value)" radius={[4, 4, 0, 0]} isAnimationActive={false} />
      </BarChart>
    </ChartContainer>
  )
}
