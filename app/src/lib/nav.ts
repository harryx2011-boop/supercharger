// The open tab and the item to highlight as app-wide state: a screen sends the user elsewhere (a
// health fix opens Tweaks), and a notification click or a second launch sends a `nav` event.
import { useSyncExternalStore } from "react"
import { isTauri } from "@tauri-apps/api/core"
import { listen } from "@tauri-apps/api/event"

export type Nav = { tab: string; focus: string | null; seq: number }

let state: Nav = { tab: "", focus: null, seq: 0 }
const listeners = new Set<() => void>()
const subscribe = (f: () => void) => (listeners.add(f), () => void listeners.delete(f))

export function goTo(tab: string, focus?: string | null) {
  state = { tab, focus: focus ?? null, seq: state.seq + 1 }
  listeners.forEach((f) => f())
}

export const navNow = () => state
export const isFocused = (id: string) => state.focus === id

/** `?tab=<id>&focus=<item>` from a deep link; an unknown tab falls back and drops the focus. */
export function readNav(search: string, tabs: string[], fallback: string) {
  const q = new URLSearchParams(search)
  const tab = q.get("tab")
  return tabs.includes(tab ?? "") ? { tab: tab!, focus: q.get("focus") } : { tab: fallback, focus: null }
}

/** Follows `nav {tab, focus?}` events in the app window; a no-op in a plain browser. */
export async function listenNav(tabs: string[]): Promise<() => void> {
  if (!isTauri()) return () => {}
  return listen<{ tab: string; focus?: string }>("nav", (e) => {
    if (tabs.includes(e.payload.tab)) goTo(e.payload.tab, e.payload.focus)
  })
}

export function useTab(initial: () => { tab: string; focus: string | null }) {
  if (!state.tab) {
    const first = initial()
    state = { ...state, ...first }
  }
  return useSyncExternalStore(subscribe, () => state.tab, () => state.tab)
}

export const useNav = () => useSyncExternalStore(subscribe, () => state, () => state)
