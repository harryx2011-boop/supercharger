import { useSyncExternalStore } from "react"

/** True while the media query matches; false where `matchMedia` does not exist (tests, SSR). */
export function useMedia(query: string): boolean {
  return useSyncExternalStore(
    (on) => {
      const m = window.matchMedia(query)
      m.addEventListener("change", on)
      return () => m.removeEventListener("change", on)
    },
    () => window.matchMedia(query).matches,
    () => false,
  )
}
