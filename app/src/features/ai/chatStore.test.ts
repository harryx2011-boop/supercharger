import { describe, expect, it, vi } from "vitest"
import type { AiEvent } from "./chat"

const handlers: ((e: { payload: AiEvent }) => void)[] = []
vi.mock("@tauri-apps/api/core", () => ({ isTauri: () => true, invoke: async () => null }))
vi.mock("@tauri-apps/api/event", () => ({ listen: async (_: string, h: (e: { payload: AiEvent }) => void) => (handlers.push(h), () => {}) }))

const { chatStore } = await import("./chatStore")

describe("chat store (UI review #6)", () => {
  it("keeps the chat and the running job when the panel unmounts, and still takes events", async () => {
    const unsub = chatStore.subscribe(() => {})
    await Promise.resolve()
    chatStore.dispatch({ type: "send", text: "why is my PC slow?" })
    chatStore.dispatch({ type: "started", jobId: "j1", conversationId: "c1" })
    unsub()

    handlers[0]({ payload: { jobId: "j1", kind: "text", text: "Chrome is busy." } })
    const back = chatStore.subscribe(() => {})
    expect(chatStore.get().jobId).toBe("j1")
    expect(chatStore.get().items).toEqual([
      { kind: "user", text: "why is my PC slow?" },
      { kind: "assistant", text: "Chrome is busy." },
    ])
    expect(handlers).toHaveLength(1)
    back()
  })
})
