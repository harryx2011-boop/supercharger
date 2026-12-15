// The browser sign-in wait (S21, S26): the pure rule for what a sign-in row shows, and the two
// commands behind it. `ai_sign_in` waits for the browser; `ai_sign_in_cancel` ends that wait and the
// waiting `ai_sign_in` then answers "Sign-in cancelled.", which is not an error.
import { call, inBrowser, type Res } from "@/lib/api/call"
import type { Ok, ProviderId } from "@/features/ai/api"

export const WAITING_TEXT = "Finish signing in in your browser"
export const CANCELLED = "Sign-in cancelled."
export const ALREADY_OPEN = "A sign-in is already open in your browser. Finish it there."

export type SignInState = { phase: "idle" | "waiting"; error: string | null; seq: number }
export type SignInAction = { type: "start"; seq: number } | { type: "reply"; seq: number; ok: boolean; message?: string } | { type: "cancel" }

export const initialSignIn: SignInState = { phase: "idle", error: null, seq: 0 }

/** The line under a failed sign-in; a cancelled one is not an error and has none. */
export const errorLine = (message: string | undefined) => (message === CANCELLED ? null : (message ?? "That did not work."))

/** `seq` names one wait: a reply that is not the current wait's (after a Cancel and a new Sign in) is ignored. */
export function signInReducer(s: SignInState, a: SignInAction): SignInState {
  switch (a.type) {
    case "start":
      return { phase: "waiting", error: null, seq: a.seq }
    case "reply":
      if (s.phase !== "waiting" || a.seq !== s.seq) return s
      return { ...s, phase: "idle", error: a.ok ? null : errorLine(a.message) }
    case "cancel":
      return { ...s, phase: "idle", error: null }
  }
}

/** What the row draws: the waiting sentence and Cancel while waiting, otherwise Sign in. */
export function signInView(s: SignInState) {
  const waiting = s.phase === "waiting"
  return { status: waiting ? WAITING_TEXT : null, showCancel: waiting, showSignIn: !waiting, error: s.error }
}

/** How long the browser build pretends to wait; a real sign-in waits as long as the browser does. */
const SAMPLE_WAIT_MS = 30_000
let sampleOpen: { provider: ProviderId; finish: (r: Ok) => void } | null = null

function sampleWait(provider: ProviderId): Promise<Res<Ok>> {
  if (sampleOpen) return Promise.resolve({ kind: "sample", data: { ok: false, message: ALREADY_OPEN } })
  return new Promise((resolve) => {
    const finish = (data: Ok) => {
      clearTimeout(timer)
      sampleOpen = null
      resolve({ kind: "sample", data })
    }
    const timer = setTimeout(() => finish({ ok: true }), SAMPLE_WAIT_MS)
    sampleOpen = { provider, finish }
  })
}

/** Opens the browser sign-in and answers when it ends. In the browser build it only plays the wait. */
export const startSignIn = (provider: ProviderId): Promise<Res<Ok>> => (inBrowser() ? sampleWait(provider) : call<Ok>("ai_sign_in", { provider }))

/** Stops the wait for `provider`. In the browser build there is no command; it only ends the wait. */
export async function cancelSignIn(provider: ProviderId): Promise<void> {
  if (inBrowser()) return void (sampleOpen?.provider === provider && sampleOpen.finish({ ok: false, message: CANCELLED }))
  await call<{ ok: boolean }>("ai_sign_in_cancel", { provider })
}
