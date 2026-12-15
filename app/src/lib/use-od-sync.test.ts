import { describe, expect, it, vi } from "vitest"
import { createOdSyncStore, type OdDeps } from "./use-od-sync"

const reply = {
  enabled: true,
  byKey: { DisableCopilot: { verdict: "set-by-od", state: "applied", at: "2026-11-18T10:00:00Z", appVersion: "2.29.0", differing: [] } },
  unknownKeys: ["SomethingNew"],
}

function fakes(over: Partial<OdDeps> = {}) {
  const handlers: (() => void)[] = []
  const unlisten = vi.fn()
  const deps: OdDeps = {
    isTauri: () => true,
    invoke: vi.fn(async () => reply),
    listen: vi.fn(async (_: string, h: () => void) => (handlers.push(h), unlisten)),
    onFocus: () => () => {},
    ...over,
  }
  return { deps, handlers, unlisten }
}

const tick = () => new Promise((r) => setTimeout(r, 0))

describe("useOdSync store (spec v0.5 A6)", () => {
  it("S36: starts loading, then holds the backend's verdicts by key", async () => {
    const { deps } = fakes()
    const store = createOdSyncStore(deps)
    const off = store.subscribe(() => {})
    expect(store.get().loading).toBe(true)
    await tick()
    expect(store.get()).toEqual({ enabled: true, loading: false, error: null, byKey: reply.byKey, unknownKeys: ["SomethingNew"] })
    expect(deps.invoke).toHaveBeenCalledWith("od_sync_state")
    off()
  })

  it("S37: a missing folder is sync off with no error", async () => {
    const { deps } = fakes({ invoke: vi.fn(async () => ({ enabled: false, byKey: {}, unknownKeys: [] })) })
    const store = createOdSyncStore(deps)
    const off = store.subscribe(() => {})
    await tick()
    expect(store.get()).toMatchObject({ enabled: false, byKey: {}, error: null, loading: false })
    off()
  })

  it("S38: an od-sync event refetches once, and unsubscribing removes the listener", async () => {
    const { deps, handlers, unlisten } = fakes()
    const store = createOdSyncStore(deps)
    const off = store.subscribe(() => {})
    await tick()
    expect(deps.listen).toHaveBeenCalledWith("od-sync", expect.any(Function))
    handlers[0]()
    await tick()
    expect(deps.invoke).toHaveBeenCalledTimes(2)
    off()
    expect(unlisten).toHaveBeenCalledTimes(1)
  })

  it("S39: in a plain browser it is off, with no error and no call", async () => {
    const { deps } = fakes({ isTauri: () => false })
    const store = createOdSyncStore(deps)
    const off = store.subscribe(() => {})
    await tick()
    expect(store.get()).toMatchObject({ enabled: false, loading: false, error: null })
    expect(deps.invoke).not.toHaveBeenCalled()
    expect(deps.listen).not.toHaveBeenCalled()
    off()
  })

  it("a failed call keeps the last good data and reports the error", async () => {
    let fail = false
    const { deps, handlers } = fakes({ invoke: vi.fn(async () => { if (fail) throw new Error("service down"); return reply }) })
    const store = createOdSyncStore(deps)
    const off = store.subscribe(() => {})
    await tick()
    fail = true
    handlers[0]()
    await tick()
    expect(store.get()).toMatchObject({ byKey: reply.byKey, error: "Error: service down", loading: false })
    off()
  })

  it("window focus refetches (the folder may have appeared since start)", async () => {
    let focus: () => void = () => {}
    const { deps } = fakes({ onFocus: (f) => ((focus = f), () => {}) })
    const store = createOdSyncStore(deps)
    const off = store.subscribe(() => {})
    await tick()
    focus()
    await tick()
    expect(deps.invoke).toHaveBeenCalledTimes(2)
    off()
  })
})
