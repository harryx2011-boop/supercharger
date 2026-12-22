// The readout strip: one instrument panel of plain numbers, ruled like a front panel.
// Composed from the card tokens and Phosphor icons; the fan reading gets the LED dot meter.
// Analytics shows all ten; the Dashboard picks a few with `only`.
import type { ReactNode } from "react"
import { ArrowDown, ArrowUp, Clock, Cpu, Fan, GraphicsCard, HardDrive, ListNumbers } from "@phosphor-icons/react"
import { DotMeter } from "@/components/brand/dot-bolt"
import { duration, num, rate } from "@/lib/format"
import type { Snapshot } from "@/lib/live"
import { cn } from "@/lib/utils"

type Readout = { label: string; icon: ReactNode; value: string; extra?: ReactNode }

export function Readouts({ snap, only, className }: { snap: Snapshot; only?: string[]; className?: string }) {
  const g = snap.gpu
  const items: Readout[] = [
    { label: "Uptime", icon: <Clock />, value: duration(snap.uptimeS) },
    { label: "Processes", icon: <ListNumbers />, value: num(snap.procCount) },
    { label: "CPU clock", icon: <Cpu />, value: snap.cpuMhz === null ? "—" : `${(snap.cpuMhz / 1000).toFixed(2)} GHz` },
    { label: "Disk read", icon: <HardDrive />, value: rate(snap.diskReadBps) },
    { label: "Disk write", icon: <HardDrive />, value: rate(snap.diskWriteBps) },
    { label: "Download", icon: <ArrowDown />, value: rate(snap.netRxBps) },
    { label: "Upload", icon: <ArrowUp />, value: rate(snap.netTxBps) },
    { label: "GPU core", icon: <GraphicsCard />, value: num(g?.coreMhz ?? null, " MHz") },
    { label: "GPU memory", icon: <GraphicsCard />, value: num(g?.memMhz ?? null, " MHz") },
    { label: "Fan", icon: <Fan />, value: num(g?.fanPct ?? null, "%"), extra: <DotMeter value={g?.fanPct ?? null} /> },
  ]
  const shown = only ? items.filter((r) => only.includes(r.label)) : items
  return (
    <section aria-label="Readouts" className={cn("grid grid-cols-2 gap-px overflow-hidden rounded-3xl border bg-border sm:grid-cols-5", className)}>
      {shown.map((r) => (
        <div key={r.label} className="flex flex-col gap-1.5 bg-card px-5 py-4">
          <span className="flex items-center gap-1.5 text-xs text-muted-foreground [&_svg]:size-3.5">
            {r.icon}
            {r.label}
          </span>
          <span className="tabular text-xl font-semibold tracking-tight">{r.value}</span>
          {r.extra}
        </div>
      ))}
    </section>
  )
}
