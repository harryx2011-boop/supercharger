// optimizerDuck sync state for the UI (spec v0.5-library-sync, A6): data only, no styling.
// Loads on first subscriber, reloads on the backend's `od-sync` event and on window focus; no timer.
import { useSyncExternalStore } from "react"
import { invoke, isTauri } from "@tauri-apps/api/core"
import { listen } from "@tauri-apps/api/event"

export type OdVerdict = "set-by-od" | "changed-since" | "reverted" | "failed" | "unverified"
export type OdKeyState = { verdict: OdVerdict; state: "applied" | "reverted" | "failed"; at: string; appVersion: string | null; differing: string[] }
export type OdSync = { enabled: boolean; loading: boolean; error: string | null; byKey: Record<string, OdKeyState>; unknownKeys: string[] }

export type OdDeps = {
  isTauri: () => boolean
  invoke: (cmd: string) => Promise<unknown>
  listen: (event: string, handler: () => void) => Promise<() => void>
  onFocus: (handler: () => void) => () => void
}

export const OD_SYNC_EVENT = "od-sync"
type Reply = { enabled?: boolean; byKey?: Record<string, OdKeyState>; unknownKeys?: string[] }

export function createOdSyncStore(deps: OdDeps) {
  let state: OdSync = { enabled: false, loading: true, error: null, byKey: {}, unknownKeys: [] }
  const subs = new Set<() => void>()
  let stops: (() => void)[] = []
  let live = false

  const set = (next: OdSync) => {
    state = next
    subs.forEach((l) => l())
  }

  const load = async () => {
    try {
      const r = (await deps.invoke("od_sync_state")) as Reply
      set({ enabled: !!r?.enabled, loading: false, error: null, byKey: r?.byKey ?? {}, unknownKeys: r?.unknownKeys ?? [] })
    } catch (e) {
      set({ ...state, loading: false, error: String(e) })
    }
  }

  const start = () => {
    live = true
    if (!deps.isTauri()) {
      set({ enabled: false, loading: false, error: null, byKey: {}, unknownKeys: [] })
      return
    }
    void load()
    stops.push(deps.onFocus(() => void load()))
    void deps.listen(OD_SYNC_EVENT, () => void load()).then((off) => (live ? stops.push(off) : off()))
  }

  const stop = () => {
    live = false
    stops.forEach((off) => off())
    stops = []
  }

  return {
    get: () => state,
    subscribe(l: () => void) {
      subs.add(l)
      if (subs.size === 1) start()
      return () => {
        subs.delete(l)
        if (subs.size === 0) stop()
      }
    },
  }
}

export const odSyncStore = createOdSyncStore({
  isTauri,
  invoke: (cmd) => invoke(cmd),
  listen: (event, handler) => listen(event, () => handler()),
  onFocus: (handler) => {
    window.addEventListener("focus", handler)
    return () => window.removeEventListener("focus", handler)
  },
})

export function useOdSync(store: ReturnType<typeof createOdSyncStore> = odSyncStore): OdSync {
  return useSyncExternalStore(store.subscribe, store.get)
}
