// AI tab calls (plan 2026-11-09-v0.3, Contract "AI" and "MCP") with browser-only sample data,
// always marked as sample.
import type { AreaLevel } from "./levels"
import type { AiEvent } from "./chat"
import chatgptMark from "./marks/chatgpt.svg"
import claudeCodeMark from "./marks/claude-code.svg"
import claudeMark from "./marks/claude.svg"
import codexMark from "./marks/codex.svg"
import geminiMark from "./marks/gemini.svg"

export type ProviderId = "claude" | "chatgpt"
export type Usage = { fiveHourPct?: number | null; weekPct?: number | null; observedT: number }
export type Provider = { id: ProviderId; signedIn: boolean; email?: string; plan?: string; via: "subscription" | "api_key" | null; usage?: Usage }
export type Status = { providers: Provider[] }
export type Model = { id: string; label: string }
export type Levels = { levels: AreaLevel[]; service: boolean }
export type Client = "claude_code" | "codex" | "gemini"
export type AgentSetup = { client: Client; found: boolean; configured: boolean; configPath: string; message?: string }
export type Ok = { ok: boolean; message?: string }
export type Approval = { id: string; tool: string; description: string; argsJson: string; agent: string; expert: boolean; expiresT: number }

export const PROVIDERS: { id: ProviderId; label: string; mark: string; plans: string; keyHint: string }[] = [
  { id: "claude", label: "Claude", mark: claudeMark, plans: "Pro or Max", keyHint: "sk-ant-…" },
  { id: "chatgpt", label: "ChatGPT", mark: chatgptMark, plans: "Plus or Pro", keyHint: "sk-…" },
]

export const CLIENTS: Record<Client, { label: string; mark: string }> = {
  claude_code: { label: "Claude Code", mark: claudeCodeMark },
  codex: { label: "Codex", mark: codexMark },
  gemini: { label: "Gemini", mark: geminiMark },
}

/** The confirm before Connect: another app's settings file is about to be rewritten. */
export function connectAsk(r: AgentSetup) {
  const label = CLIENTS[r.client].label
  return {
    title: `Connect ${label}?`,
    body: `Supercharger adds one entry, supercharger, to ${r.configPath}. Its other settings stay, though their order may change. The file is backed up next to itself first.`,
    confirm: "Connect",
  }
}

export const AGENT_NAMES: Record<string, string> = { claude_code: "Claude Code", codex: "Codex", gemini: "Gemini", builtin: "Supercharger's AI" }

/** `expiresT` from the service is unix seconds; a millisecond value is read as such. */
export const expired = (a: Approval, nowMs: number) => (a.expiresT < 1e12 ? a.expiresT * 1000 : a.expiresT) <= nowMs

/** The line under the chat: which credential is live and the plan use last seen, if any. */
export function usageLine(p: Provider | undefined) {
  if (!p?.signedIn) return null
  if (p.via === "api_key") return "Using your API key"
  const plan = p.plan ? ` ${p.plan[0].toUpperCase()}${p.plan.slice(1)}` : ""
  const u = p.usage
  const parts = [u?.fiveHourPct != null && `${Math.round(u.fiveHourPct)}% of this 5-hour window`, u?.weekPct != null && `${Math.round(u.weekPct)}% of this week`].filter(Boolean)
  return `Using your${plan} plan${parts.length ? ` · ${parts.join(" · ")}` : ""}`
}

export const sampleStatus = (): Status => ({
  providers: [
    { id: "claude", signedIn: true, email: "harry@example.com", plan: "max", via: "subscription", usage: { fiveHourPct: 18, weekPct: 6, observedT: Date.now() / 1000 } },
    { id: "chatgpt", signedIn: false, via: null },
  ],
})

export const sampleModels = (): Model[] => [
  { id: "claude-opus-5-5", label: "Claude Opus 5.5" },
  { id: "claude-sonnet-5-5", label: "Claude Sonnet 5.5" },
  { id: "claude-haiku-5-5", label: "Claude Haiku 5.5" },
]

export const sampleLevels = (): Levels => ({ levels: [{ area: "memory", level: "clean" }, { area: "storage", level: "clean" }], service: true })

export const sampleAgents = (): AgentSetup[] => [
  { client: "claude_code", found: true, configured: true, configPath: "C:\\Users\\harry\\.claude.json" },
  { client: "codex", found: true, configured: false, configPath: "C:\\Users\\harry\\.codex\\config.toml" },
  { client: "gemini", found: false, configured: false, configPath: "C:\\Users\\harry\\.gemini\\settings.json" },
]

/** A browser-only answer to "why is my PC slow?", played as events. */
export function sampleTurn(jobId: string): AiEvent[] {
  const call = (callId: string, tool: string, result: unknown): AiEvent[] => [
    { jobId, kind: "tool_call", callId, tool, args: {} },
    { jobId, kind: "tool_result", callId, tool, result },
  ]
  return [
    { jobId, kind: "text", text: "I'll check what is busy, recent stutters and overall health." },
    ...call("s1", "culprits", [{ app: "Chrome", cpu: 31, memBytes: 6.2e9, reasons: ["62 tabs", "memory still growing"] }]),
    ...call("s2", "stutters_list", [{ id: "st1", kind: "frame", app: "Cyberpunk 2077", summary: "3 frame spikes at 21:14" }]),
    ...call("s3", "health", { items: [{ id: "ram", level: "warn", title: "Memory is 84% used" }] }),
    { jobId, kind: "text", text: "Chrome is the main load: 31% CPU and 6.2 GB of memory, still growing. Memory is 84% used, which fits the 21:14 stutter in Cyberpunk. Closing Chrome tabs you are not using would help most. I can also free standby memory once Memory is raised to Clean." },
    { jobId, kind: "done" },
  ]
}
