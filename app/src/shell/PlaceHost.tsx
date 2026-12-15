import { lazy, Suspense, type ComponentType, type LazyExoticComponent } from "react"
import { Charging } from "@/components/brand/dot-bolt"
import type { Place, PlaceProps } from "@/places/registry"

const screens = new Map<string, LazyExoticComponent<ComponentType<PlaceProps>>>()

function screenOf(place: Place) {
  let screen = screens.get(place.id)
  if (!screen) {
    screen = lazy(place.load)
    screens.set(place.id, screen)
  }
  return screen
}

/** Loads the open place module on first use and renders it. */
export function PlaceHost({ place, ...props }: PlaceProps & { place: Place }) {
  const Screen = screenOf(place)
  return (
    <Suspense fallback={<Charging />}>
      <Screen {...props} />
    </Suspense>
  )
}
