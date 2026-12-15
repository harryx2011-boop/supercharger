import { gb } from "@/components/charts"
import { Row } from "@/ui/Row"
import { Section } from "@/ui/Section"
import { cn } from "@/lib/utils"
import { MemoryBar, SWATCH } from "./MemoryBar"
import type { MemoryPart } from "./memory-rules"

type Props = { parts: MemoryPart[]; totalGb: number }

/** The headline figure, the one bar and the three parts as ruled rows: each says what it is and carries its GB at the right edge. */
export function CompositionSection({ parts, totalGb }: Props) {
  const [apps] = parts
  return (
    <Section title="Composition">
      <div className="flex flex-col gap-5 py-6">
        <p className="text-56 font-semibold tabular-nums">
          {gb(apps.gb)} <span className="text-20 font-normal text-muted-foreground">used by apps, of {Math.round(totalGb)} GB</span>
        </p>
        <MemoryBar parts={parts} />
      </div>
      <div className="border-t border-border">
        {parts.map((p) => (
          <Row
            key={p.name}
            title={
              <span className="flex items-center gap-2.5">
                <span aria-hidden className={cn("size-3 shrink-0 rounded-xs", SWATCH[p.name])} />
                {p.name}
              </span>
            }
            sentence={p.text}
            control={<span className="font-mono text-16 tabular-nums">{gb(p.gb)}</span>}
          />
        ))}
      </div>
    </Section>
  )
}
