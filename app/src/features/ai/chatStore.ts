// The chat lives here, not in ChatPanel: a tab switch unmounts the panel, and the conversation,
// the running job and a pending inline ask must survive it (UI review #6). The ai-event
// listener starts once and stays, so events keep arriving while another tab is open.
import { listen } from "@tauri-apps/api/event"
import { inBrowser } from "@/lib/api/call"
import type { ProviderId } from "./api"
import { initial, reduce, type Action, type AiEvent, type Chat } from "./chat"

let state: Chat = initial
let listening = false
const subs = new Set<() => void>()
/** Sample-mode timers (browser only), kept here so Stop still reaches them after a remount. */
let timers: ReturnType<typeof setTimeout>[] = []

function dispatch(a: Action) {
  state = reduce(state, a)
  subs.forEach((f) => f())
}

function subscribe(f: () => void) {
  subs.add(f)
  if (!listening && !inBrowser()) {
    listening = true
    void listen<AiEvent>("ai-event", (e) => dispatch({ type: "event", event: e.payload }))
  }
  return () => void subs.delete(f)
}

export const chatStore = {
  /** The provider the user picked; the conversation belongs to it, so it survives a remount too. */
  provider: null as ProviderId | null,
  get: () => state,
  dispatch,
  subscribe,
  setTimers: (t: ReturnType<typeof setTimeout>[]) => void (timers = t),
  clearTimers: () => timers.forEach(clearTimeout),
}
