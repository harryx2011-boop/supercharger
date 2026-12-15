import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip"
import { goTo } from "@/lib/nav"
import type { Place } from "@/places/registry"
import { cn } from "@/lib/utils"

type RailItemProps = { place: Place; current: boolean; expanded: boolean }

export function RailItem({ place, current, expanded }: RailItemProps) {
  const Icon = place.icon
  const row = (
    <button
      type="button"
      data-rail-item
      aria-current={current ? "page" : undefined}
      aria-label={place.label}
      tabIndex={current ? 0 : -1}
      onClick={() => goTo(place.id)}
      className={cn(
        "group press focus-ring relative flex h-9 w-full items-center rounded-sm text-14 font-medium text-muted-foreground hover:bg-card hover:text-foreground aria-[current=page]:bg-card aria-[current=page]:text-foreground",
        expanded ? "gap-3 pr-3 pl-6" : "justify-center",
      )}
    >
      <span
        aria-hidden
        data-rail-dot
        className={cn("absolute size-1.5 rounded-full bg-primary opacity-0 group-aria-[current=page]:opacity-100", expanded ? "left-2" : "left-0.5")}
      />
      <Icon size={20} aria-hidden className="shrink-0" />
      {expanded && <span className="min-w-0 truncate">{place.label}</span>}
    </button>
  )
  if (expanded) return row
  return (
    <Tooltip>
      <TooltipTrigger asChild>{row}</TooltipTrigger>
      <TooltipContent side="right">{place.label}</TooltipContent>
    </Tooltip>
  )
}
