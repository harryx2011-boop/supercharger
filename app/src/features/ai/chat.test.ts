import { describe, expect, it } from "vitest"
import { initial, reduce, type AiEvent, type Chat } from "./chat"

const ev = (e: Partial<AiEvent> & Pick<AiEvent, "kind">): AiEvent => ({ jobId: "j1", ...e })
const run = (s: Chat, ...events: AiEvent[]) => events.reduce((acc, e) => reduce(acc, { type: "event", event: e }), s)
const started = () => reduce(reduce(initial, { type: "send", text: "why is my PC slow?" }), { type: "started", jobId: "j1", conversationId: "c1" })

describe("chat reducer", () => {
  it("streams text into one assistant message", () => {
    const s = run(started(), ev({ kind: "text", text: "Chrome " }), ev({ kind: "text", text: "is busy." }), ev({ kind: "done" }))
    expect(s.items).toEqual([
      { kind: "user", text: "why is my PC slow?" },
      { kind: "assistant", text: "Chrome is busy." },
    ])
    expect(s.jobId).toBeNull()
    expect(s.conversationId).toBe("c1")
  })

  it("shows one row per tool call with its result, between the text around it", () => {
    const s = run(
      started(),
      ev({ kind: "text", text: "Let me look." }),
      ev({ kind: "tool_call", callId: "a", tool: "culprits", args: {} }),
      ev({ kind: "tool_result", callId: "a", tool: "culprits", result: [{ app: "Chrome" }] }),
      ev({ kind: "text", text: "Chrome." }),
    )
    expect(s.items.map((i) => i.kind)).toEqual(["user", "assistant", "tool", "assistant"])
    expect(s.items[2]).toMatchObject({ kind: "tool", callId: "a", tool: "culprits", result: [{ app: "Chrome" }], state: "done" })
  })

  it("asks inline for a Tune tool and records a refusal message", () => {
    let s = run(started(), ev({ kind: "tool_call", callId: "a", tool: "startup_toggle", args: { id: "x" } }), ev({ kind: "approval", callId: "a", tool: "startup_toggle", needsUac: false }))
    expect(s.items[1]).toMatchObject({ state: "ask" })
    s = reduce(s, { type: "answered", callId: "a" })
    expect(s.items[1]).toMatchObject({ state: "running" })
    s = run(s, ev({ kind: "tool_result", callId: "a", message: "the user declined this." }))
    expect(s.items[1]).toMatchObject({ state: "failed", message: "the user declined this." })
  })

  it("an Expert tool waits on the Windows permission dialog", () => {
    const s = run(started(), ev({ kind: "tool_call", callId: "a", tool: "tweaks_apply", args: {} }), ev({ kind: "approval", callId: "a", needsUac: true }))
    expect(s.items[1]).toMatchObject({ state: "uac" })
  })

  it("keeps events that arrive before the job id and drops other jobs' events", () => {
    let s = reduce(initial, { type: "send", text: "hi" })
    s = run(s, ev({ kind: "text", text: "early " }))
    s = reduce(s, { type: "started", jobId: "j1", conversationId: "c1" })
    s = run(s, ev({ kind: "text", text: "late" }), { jobId: "other", kind: "text", text: "not mine" })
    expect(s.items[1]).toEqual({ kind: "assistant", text: "early late" })
  })

  it("an error or a stop ends the turn with a note", () => {
    const err = run(started(), ev({ kind: "error", message: "Claude answered HTTP 429: rate limited" }))
    expect(err.items[err.items.length - 1]).toEqual({ kind: "note", text: "Claude answered HTTP 429: rate limited", error: true })
    expect(err.jobId).toBeNull()
    const stopped = run(started(), ev({ kind: "tool_call", callId: "a", tool: "storage_scan", args: {} }), ev({ kind: "done", message: "Stopped." }))
    expect(stopped.items[stopped.items.length - 1]).toEqual({ kind: "note", text: "Stopped." })
    expect(stopped.items[1]).toMatchObject({ state: "failed" })
    const failed = reduce(reduce(initial, { type: "send", text: "hi" }), { type: "failed", message: "Sign in first." })
    expect(failed.jobId).toBeNull()
    expect(failed.items[failed.items.length - 1]).toEqual({ kind: "note", text: "Sign in first.", error: true })
  })

  it("reset starts a new conversation", () => {
    expect(reduce(run(started(), ev({ kind: "done" })), { type: "reset" })).toEqual(initial)
  })
})

describe("inline ask detail (UI review #9)", () => {
  it("keeps what the tool does and which program it changes, so Allow does not rest on the model's word", () => {
    const s = run(
      started(),
      ev({ kind: "tool_call", callId: "a", tool: "proc_action", args: { pid: 4120, action: "end" } }),
      ev({ kind: "approval", callId: "a", tool: "proc_action", needsUac: false, description: "End, trim or lower a process", target: "chrome.exe" }),
    )
    expect(s.items[s.items.length - 1]).toMatchObject({ state: "ask", description: "End, trim or lower a process", target: "chrome.exe", args: { pid: 4120, action: "end" } })
  })
})
