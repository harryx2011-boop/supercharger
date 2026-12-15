import { describe, expect, it } from "vitest"
import { connectAsk, expired, sampleTurn, usageLine } from "./api"
import { initial, reduce } from "./chat"

describe("plan line under the chat", () => {
  it("names the credential and the last-seen use, never a made-up number", () => {
    expect(usageLine({ id: "claude", signedIn: true, plan: "max", via: "subscription", usage: { fiveHourPct: 18.4, weekPct: null, observedT: 1 } })).toBe("Using your Max plan · 18% of this 5-hour window")
    expect(usageLine({ id: "claude", signedIn: true, plan: "pro", via: "subscription" })).toBe("Using your Pro plan")
    expect(usageLine({ id: "chatgpt", signedIn: true, via: "api_key" })).toBe("Using your API key")
    expect(usageLine({ id: "chatgpt", signedIn: false, via: null })).toBeNull()
  })
})

describe("approval expiry", () => {
  it("reads expiresT in seconds or milliseconds", () => {
    const a = { id: "1", tool: "tweaks_apply", description: "", argsJson: "{}", agent: "codex", expert: true }
    expect(expired({ ...a, expiresT: 1_000 }, 999_000)).toBe(false)
    expect(expired({ ...a, expiresT: 1_000 }, 1_000_000)).toBe(true)
    expect(expired({ ...a, expiresT: 2_000_000_000_000 }, 1_999_999_999_999)).toBe(false)
  })
})

describe("browser sample turn", () => {
  it("plays culprits, stutters_list and health, then an answer", () => {
    let s = reduce(reduce(initial, { type: "send", text: "why is my PC slow?" }), { type: "started", jobId: "sample", conversationId: "c" })
    for (const e of sampleTurn("sample")) s = reduce(s, { type: "event", event: e })
    expect(s.items.filter((i) => i.kind === "tool").map((i) => i.kind === "tool" && i.tool)).toEqual(["culprits", "stutters_list", "health"])
    expect(s.items[s.items.length - 1]?.kind).toBe("assistant")
    expect(s.jobId).toBeNull()
  })
})

describe("connect confirm", () => {
  it("names the file, the one entry it adds and the backup before anything is written", () => {
    const a = connectAsk({ client: "claude_code", found: true, configured: false, configPath: "C:\Users\h\.claude.json" })
    expect(a.title).toBe("Connect Claude Code?")
    expect(a.body).toContain("C:\Users\h\.claude.json")
    expect(a.body).toContain("one entry, supercharger")
    expect(a.body).toContain("backed up")
    expect(a.confirm).toBe("Connect")
  })
})
