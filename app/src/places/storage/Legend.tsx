// The legend: every category, in the bar's order read row by row, with its size. Hover or focus
// lights the block in the bar; a click keeps it lit until the same row is clicked again.
import type { CategoryTotal } from "@/features/storage/api"
import { categoryById } from "@/features/storage/categories"
import { bytes } from "@/lib/format"
import { cn } from "@/lib/utils"

type Props = {
  cats: CategoryTotal[]
  active: string | null
  pinned: string | null
  onHover: (id: string | null) => void
  onPin: (id: string) => void
}

export function Legend({ cats, active, pinned, onHover, onPin }: Props) {
  return (
    <div role="group" aria-label="Categories" className="@container">
      <div className="grid grid-cols-2 gap-x-8 @min-[560px]:grid-cols-3" onPointerLeave={() => onHover(null)}>
        {cats.map((c) => {
          const k = categoryById.get(c.id)!
          const on = active === c.id
          return (
            <button
              key={c.id}
              type="button"
              aria-label={`${k.label}, ${bytes(c.bytes)}`}
              aria-pressed={pinned === c.id}
              title={k.blurb}
              data-active={on || undefined}
              onPointerEnter={() => onHover(c.id)}
              onFocus={() => onHover(c.id)}
              onBlur={() => onHover(null)}
              onClick={() => onPin(c.id)}
              className={cn(
                "focus-ring -mx-3 flex h-9 min-w-0 items-center gap-3 rounded-sm px-3 text-left text-14 transition-colors duration-(--dur-fast) ease-(--ease-out)",
                on ? "bg-accent text-foreground" : active || !c.bytes ? "text-muted-foreground" : "text-foreground",
              )}
            >
              <span aria-hidden className="size-2.5 shrink-0 rounded-full" style={{ background: k.color }} />
              <span className="min-w-0 flex-1 truncate">{k.label}</span>
              <span className={cn("font-mono text-12 tabular-nums", on ? "text-foreground" : "text-muted-foreground")}>{bytes(c.bytes)}</span>
            </button>
          )
        })}
      </div>
    </div>
  )
}
