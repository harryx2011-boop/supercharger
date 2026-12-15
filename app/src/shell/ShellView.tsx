import type { ReactNode } from "react"
import { resolvePlace } from "@/places/registry"
import { PlaceHeader } from "./PlaceHeader"
import { Rail } from "./Rail"

type ShellViewProps = {
  /** A place id (not an old tab id). */
  placeId: string
  /** Where the numbers come from; null before the first read. */
  source: "live" | "sample" | null
  /** A failed live read, as a plain line. */
  error: string | null
  expanded: boolean
  children?: ReactNode
}

/** The shell markup: rail, title area with the one sample marker, and the scrolling place body. */
export function ShellView({ placeId, source, error, expanded, children }: ShellViewProps) {
  const { place } = resolvePlace(placeId)
  return (
    <div className="flex h-full">
      <Rail current={place.id} expanded={expanded} />
      <main className="relative flex min-w-0 flex-1 flex-col overflow-hidden">
        <PlaceHeader place={place} sample={source === "sample"} error={error} />
        <div className="scroll-thin min-h-0 flex-1 overflow-y-auto pb-(--apply-room)">{children}</div>
      </main>
    </div>
  )
}
