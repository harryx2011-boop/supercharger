import type { Place } from "@/places/registry"
import { SampleMarker } from "@/ui/SampleMarker"

type PlaceHeaderProps = { place: Place; sample: boolean; error: string | null }

export function PlaceHeader({ place, sample, error }: PlaceHeaderProps) {
  return (
    <header className="flex items-start justify-between gap-6 px-(--gutter) pt-6 pb-4">
      <div className="min-w-0">
        <h1 className="text-28 font-semibold tracking-tight">{place.label}</h1>
        {place.blurb && <p className="mt-2 max-w-[64ch] text-14 text-muted-foreground">{place.blurb}</p>}
        {error && (
          <p role="alert" className="mt-2 text-14 text-destructive">
            {error}
          </p>
        )}
      </div>
      {sample && <SampleMarker />}
    </header>
  )
}
