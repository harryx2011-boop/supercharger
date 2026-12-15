import type { Tweak } from "./queue"

/** The picked card's id while a card with that id is on screen; a pick the filter hides is dropped. */
export function keepPicked(picked: string | null, shown: Tweak[]): string | null {
  return shown.some((t) => t.id === picked) ? picked : null
}
