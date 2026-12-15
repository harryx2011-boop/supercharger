import { beforeEach, describe, expect, it, vi } from "vitest"

const tauri = { on: true, calls: [] as [string, Record<string, unknown>][] }
vi.mock("@tauri-apps/api/core", () => ({
  isTauri: () => tauri.on,
  invoke: async (n: string, a: Record<string, unknown>) => (tauri.calls.push([n, a]), { ok: true }),
}))
vi.mock("@tauri-apps/api/event", () => ({ listen: async () => () => {} }))

const { ALREADY_OPEN, CANCELLED, WAITING_TEXT, cancelSignIn, errorLine, initialSignIn, signInReducer, signInView, startSignIn } = await import("./signIn")

describe("S21: sign-in wait", () => {
  beforeEach(() => {
    tauri.on = true
    tauri.calls = []
  })

  it("a started sign-in shows Finish signing in in your browser and a Cancel button, and no Sign in button", () => {
    const s = signInReducer(initialSignIn, { type: "start", seq: 1 })
    expect(signInView(s)).toEqual({ status: "Finish signing in in your browser", showCancel: true, showSignIn: false, error: null })
    expect(WAITING_TEXT).toBe("Finish signing in in your browser")
  })

  it("Cancel restores the Sign in button and clears the wait", () => {
    const waiting = signInReducer(initialSignIn, { type: "start", seq: 1 })
    const s = signInReducer(waiting, { type: "cancel" })
    expect(signInView(s)).toEqual({ status: null, showCancel: false, showSignIn: true, error: null })
  })

  it("Cancel calls ai_sign_in_cancel with the provider by name", async () => {
    await cancelSignIn("claude")
    expect(tauri.calls).toEqual([["ai_sign_in_cancel", { provider: "claude", args: { provider: "claude" } }]])
  })

  it("the cancelled reply is not an error: no error line is shown for Sign-in cancelled.", () => {
    expect(CANCELLED).toBe("Sign-in cancelled.")
    expect(errorLine(CANCELLED)).toBeNull()
    const waiting = signInReducer(initialSignIn, { type: "start", seq: 1 })
    const s = signInReducer(waiting, { type: "reply", seq: 1, ok: false, message: CANCELLED })
    expect(signInView(s)).toEqual({ status: null, showCancel: false, showSignIn: true, error: null })
  })

  it("a failed sign-in shows its message; a second Sign in during a wait shows the already-open message", () => {
    expect(errorLine(undefined)).toBe("That did not work.")
    const waiting = signInReducer(initialSignIn, { type: "start", seq: 1 })
    expect(signInView(signInReducer(waiting, { type: "reply", seq: 1, ok: false, message: ALREADY_OPEN })).error).toBe(
      "A sign-in is already open in your browser. Finish it there.",
    )
  })

  it("a signed-in reply ends the wait with no error", () => {
    const waiting = signInReducer(initialSignIn, { type: "start", seq: 1 })
    expect(signInView(signInReducer(waiting, { type: "reply", seq: 1, ok: true })).showSignIn).toBe(true)
  })

  it("the late cancelled reply of an old wait cannot end a newer wait", () => {
    const first = signInReducer(initialSignIn, { type: "start", seq: 1 })
    const cancelled = signInReducer(first, { type: "cancel" })
    const second = signInReducer(cancelled, { type: "start", seq: 2 })
    const late = signInReducer(second, { type: "reply", seq: 1, ok: false, message: CANCELLED })
    expect(signInView(late).showCancel).toBe(true)
  })

  it("a reply after Cancel changes nothing", () => {
    const first = signInReducer(initialSignIn, { type: "start", seq: 1 })
    const cancelled = signInReducer(first, { type: "cancel" })
    expect(signInReducer(cancelled, { type: "reply", seq: 1, ok: false, message: "boom" })).toBe(cancelled)
  })

  it("in sample mode (no Tauri) Cancel only stops the wait: no command is called and the wait resolves cancelled", async () => {
    tauri.on = false
    const wait = startSignIn("chatgpt")
    await cancelSignIn("chatgpt")
    const r = await wait
    expect(r).toEqual({ kind: "sample", data: { ok: false, message: CANCELLED } })
    expect(tauri.calls).toEqual([])
  })

  it("in sample mode a second Sign in during a wait answers with the already-open message", async () => {
    tauri.on = false
    const first = startSignIn("claude")
    const second = await startSignIn("chatgpt")
    expect(second).toEqual({ kind: "sample", data: { ok: false, message: ALREADY_OPEN } })
    await cancelSignIn("claude")
    await first
  })

  it("in the window Sign in calls ai_sign_in with the provider (the invoke is mocked here; no browser opens)", async () => {
    await startSignIn("claude")
    expect(tauri.calls.map(([n]) => n)).toEqual(["ai_sign_in"])
  })
})
