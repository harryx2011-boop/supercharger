import { describe, expect, it, vi } from "vitest"

const handlers: ((e: { payload: { visible: boolean } }) => void)[] = []
vi.mock("@tauri-apps/api/core", () => ({ isTauri: () => true }))
vi.mock("@tauri-apps/api/event", () => ({ listen: async (_: string, h: (e: { payload: { visible: boolean } }) => void) => (handlers.push(h), () => {}) }))

const { appHidden } = await import("./visibility")

describe("app visibility", () => {
  it("follows the backend's app-visibility event, since WebView2 still says visible in the tray", async () => {
    expect(appHidden()).toBe(false)
    await Promise.resolve()
    expect(handlers).toHaveLength(1)
    handlers[0]({ payload: { visible: false } })
    expect(appHidden()).toBe(true)
    handlers[0]({ payload: { visible: true } })
    expect(appHidden()).toBe(false)
    appHidden()
    expect(handlers).toHaveLength(1)
  })
})
