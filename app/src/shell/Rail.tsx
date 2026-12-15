import type { KeyboardEvent } from "react"
import { DotBolt } from "@/components/brand/dot-bolt"
import { PLACES } from "@/places/registry"
import { cn } from "@/lib/utils"
import { RailItem } from "./RailItem"
import { railTarget } from "./railKeys"

const GROUPS = [1, 2, 3] as const

type RailProps = { current: string; expanded: boolean }

export function Rail({ current, expanded }: RailProps) {
  function onKeyDown(e: KeyboardEvent<HTMLElement>) {
    const rows = Array.from(e.currentTarget.querySelectorAll<HTMLElement>("[data-rail-item]"))
    const to = railTarget(e.key, rows.indexOf(document.activeElement as HTMLElement), rows.length)
    if (to === null) return
    e.preventDefault()
    rows[to].focus()
  }

  return (
    <nav
      aria-label="Places"
      onKeyDown={onKeyDown}
      className={cn("flex shrink-0 flex-col border-r bg-sidebar pt-6 pb-4", expanded ? "w-(--rail-w) px-3" : "w-(--rail-w-icons) px-2")}
    >
      <div className={cn("mb-4 flex h-9 items-center gap-3", expanded ? "px-2" : "justify-center")}>
        <DotBolt size={28} title="Supercharger" />
        {expanded && <span className="min-w-0 truncate text-16 font-semibold">Supercharger</span>}
      </div>
      {GROUPS.map((g) => (
        <div key={g} data-rail-group className="flex flex-col gap-1 border-t py-3">
          {PLACES.filter((p) => p.group === g).map((p) => (
            <RailItem key={p.id} place={p} current={p.id === current} expanded={expanded} />
          ))}
        </div>
      ))}
    </nav>
  )
}
