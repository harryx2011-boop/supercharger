// Chat state for the AI tab (plan 2026-11-09-v0.3, `ai-event`): the user's lines, streamed
// answers, and one row per tool call with its result or refusal. Pure, so it is tested alone.

export type AiEvent = {
  jobId: string
  kind: "text" | "tool_call" | "tool_result" | "approval" | "done" | "error"
  text?: string
  callId?: string
  tool?: string
  args?: unknown
  result?: unknown
  needsUac?: boolean
  /** With an approval: what the tool does (registry) and the program a pid names now. */
  description?: string
  target?: string
  message?: string
}

/** ask: Allow/Deny inline. uac: waiting on the Windows permission dialog. */
export type ToolState = "running" | "ask" | "uac" | "done" | "failed"
export type ToolItem = { kind: "tool"; callId: string; tool: string; args: unknown; state: ToolState; result?: unknown; message?: string; description?: string; target?: string }
export type Item = { kind: "user"; text: string } | { kind: "assistant"; text: string } | ToolItem | { kind: "note"; text: string; error?: boolean }

/** `jobId` is "pending" between Send and the reply that names the job. */
export type Chat = { items: Item[]; jobId: string | null; conversationId: string | null; early: AiEvent[] }

export type Action =
  | { type: "send"; text: string }
  | { type: "started"; jobId: string; conversationId: string }
  | { type: "failed"; message: string }
  | { type: "event"; event: AiEvent }
  | { type: "answered"; callId: string }
  | { type: "reset" }

export const initial: Chat = { items: [], jobId: null, conversationId: null, early: [] }

const PENDING = "pending"
const open = (t: ToolItem) => t.state === "running" || t.state === "ask" || t.state === "uac"

function patchTool(items: Item[], callId: string | undefined, f: (t: ToolItem) => ToolItem): Item[] {
  return items.map((i) => (i.kind === "tool" && i.callId === callId ? f(i) : i))
}

function end(s: Chat, note?: Item): Chat {
  const items = s.items.map((i) => (i.kind === "tool" && open(i) ? { ...i, state: "failed" as const } : i))
  return { ...s, jobId: null, items: note ? [...items, note] : items }
}

function apply(s: Chat, e: AiEvent): Chat {
  const items = s.items
  switch (e.kind) {
    case "text": {
      const last = items[items.length - 1]
      if (last?.kind === "assistant") return { ...s, items: [...items.slice(0, -1), { ...last, text: last.text + (e.text ?? "") }] }
      return { ...s, items: [...items, { kind: "assistant", text: e.text ?? "" }] }
    }
    case "tool_call":
      if (items.some((i) => i.kind === "tool" && i.callId === e.callId)) return s
      return { ...s, items: [...items, { kind: "tool", callId: e.callId ?? "", tool: e.tool ?? "", args: e.args, state: "running" }] }
    case "approval":
      return { ...s, items: patchTool(items, e.callId, (t) => ({ ...t, state: e.needsUac ? "uac" : "ask", description: e.description, target: e.target })) }
    case "tool_result":
      return { ...s, items: patchTool(items, e.callId, (t) => ({ ...t, state: e.message ? "failed" : "done", result: e.result, message: e.message })) }
    case "done":
      return end(s, e.message ? { kind: "note", text: e.message } : undefined)
    case "error":
      return end(s, { kind: "note", text: e.message ?? "Something went wrong.", error: true })
  }
}

export function reduce(s: Chat, a: Action): Chat {
  switch (a.type) {
    case "send":
      return { ...s, jobId: PENDING, early: [], items: [...s.items, { kind: "user", text: a.text }] }
    case "started":
      return s.early.filter((e) => e.jobId === a.jobId).reduce(apply, { ...s, jobId: a.jobId, conversationId: a.conversationId, early: [] })
    case "failed":
      return end({ ...s, early: [] }, { kind: "note", text: a.message, error: true })
    case "event":
      if (s.jobId === PENDING) return { ...s, early: [...s.early, a.event] }
      return a.event.jobId === s.jobId ? apply(s, a.event) : s
    case "answered":
      return { ...s, items: patchTool(s.items, a.callId, (t) => ({ ...t, state: "running" })) }
    case "reset":
      return initial
  }
}
