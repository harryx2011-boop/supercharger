import { gb } from "@/components/charts"
import { cn } from "@/lib/utils"
import type { MemoryPart } from "./memory-rules"

/** What each part looks like in the bar: apps solid, cache a grey step, free memory yellow. */
export const SWATCH: Record<MemoryPart["name"], string> = {
  Apps: "bg-foreground",
  Cache: "bg-line-hi",
  Free: "bg-primary",
}

/** One bar in three parts, 2 px apart, with no card around it. The reading is the label for screen readers. */
export function MemoryBar({ parts }: { parts: MemoryPart[] }) {
  const reading = parts.map((p) => `${p.name} ${gb(p.gb)}`).join(", ")
  return (
    <div role="img" aria-label={`Memory split: ${reading}`} className="flex h-6 gap-0.5 overflow-hidden rounded-sm">
      {parts.map((p) => (
        <div key={p.name} className={cn("min-w-0.5 first:rounded-l-sm last:rounded-r-sm", SWATCH[p.name])} style={{ flexGrow: p.gb }} />
      ))}
    </div>
  )
}
