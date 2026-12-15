import { DEFAULT_PLACE, PLACES } from "@/places/registry"

export const PLACE_KEY = "sc.place"

/** The place open when the app last closed; the first launch and a stale id open Dashboard. */
export function loadPlace(): string {
  try {
    const id = globalThis.localStorage?.getItem(PLACE_KEY) ?? ""
    return PLACES.some((p) => p.id === id) ? id : DEFAULT_PLACE
  } catch {
    return DEFAULT_PLACE
  }
}

export function savePlace(id: string) {
  try {
    globalThis.localStorage?.setItem(PLACE_KEY, id)
  } catch {
    return
  }
}
