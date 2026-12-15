import { Spark } from "@/components/charts"
import { RowSkeleton } from "@/ui/RowSkeleton"
import { Section } from "@/ui/Section"
import { split } from "@/lib/live"
import type { PlaceProps } from "../registry"
import { AppMemoryList } from "./AppMemoryList"
import { CompositionSection } from "./CompositionSection"
import { memoryParts } from "./memory-rules"

export default function Place({ live }: PlaceProps) {
  const { snap, hist } = live
  if (!snap) return <RowSkeleton />
  const m = split(snap)
  return (
    <div className="flex flex-col gap-10 px-(--gutter) pb-8">
      <CompositionSection parts={memoryParts(m)} totalGb={m.totalGb} />
      <Section title="Last minute">
        <Spark data={hist.ram} color="var(--chart-5)" label="Apps and cache" className="mt-4 h-32" />
      </Section>
      <AppMemoryList procs={snap.procs} />
    </div>
  )
}
