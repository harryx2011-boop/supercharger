import { useEffect } from "react"
import { Charging } from "@/components/brand/dot-bolt"
import { listenNav, readNav, useTab } from "@/lib/nav"
import { useLive } from "@/lib/use-live"
import { NAV_IDS, resolvePlace } from "@/places/registry"
import { loadPlace, savePlace } from "./lastPlace"
import { PlaceHost } from "./PlaceHost"
import { ShellView } from "./ShellView"
import { useRailExpanded } from "./useRailExpanded"

export function Shell() {
  const live = useLive()
  const tab = useTab(() => readNav(window.location.search, NAV_IDS, loadPlace()))
  useEffect(() => {
    const stop = listenNav(NAV_IDS)
    return () => void stop.then((f) => f())
  }, [])
  const { place, section } = resolvePlace(tab)
  useEffect(() => savePlace(place.id), [place.id])
  const expanded = useRailExpanded()

  return (
    <ShellView placeId={place.id} source={live.snap?.source ?? null} error={live.error} expanded={expanded}>
      {live.snap ? <PlaceHost key={tab} place={place} section={section} live={live} /> : <Charging />}
    </ShellView>
  )
}
