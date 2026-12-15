/// <reference types="node" />
import { readdirSync, readFileSync } from "node:fs"
import { join } from "node:path"
import { fileURLToPath } from "node:url"
import { describe, expect, it, vi } from "vitest"
import { renderToStaticMarkup } from "react-dom/server"

vi.mock("@tauri-apps/api/core", () => ({ isTauri: () => false, invoke: async () => ({}) }))
vi.mock("@tauri-apps/api/event", () => ({ listen: async () => () => {} }))

const { default: Place } = await import("./Place")
const { Chat } = await import("./Chat")
const { ChatLog } = await import("./ChatLog")
const { LevelRows } = await import("./Levels")
const { AgentRows } = await import("./Agents")
const { sampleAgents, sampleLevels } = await import("@/features/ai/api")

const here = fileURLToPath(new URL(".", import.meta.url))
const feature = fileURLToPath(new URL("../../features/ai/", import.meta.url))
const sources = (dir: string) => readdirSync(dir).filter((f) => /\.tsx?$/.test(f) && !/\.test\./.test(f)).map((f) => [join(dir, f), f] as const)
const signedIn = [{ id: "claude" as const, signedIn: true, via: "subscription" as const, plan: "max" }]

describe("AI place", () => {
  it("the sections are Chat, Accounts, What the AI May Do and Connect Your Agents", () => {
    const html = renderToStaticMarkup(<Place live={{} as never} />)
    expect([...html.matchAll(/<h2[^>]*>([^<]*)<\/h2>/g)].map((m) => m[1])).toEqual(["Chat", "Accounts", "What the AI May Do", "Connect Your Agents"])
  })

  it("the place pads itself with the gutter, draws no title and no Sample data marker", () => {
    const html = renderToStaticMarkup(<Place live={{} as never} />)
    expect(html).toContain("px-(--gutter)")
    expect(html).not.toMatch(/<h1|Sample data/)
  })

  it("S22: no sparkle icon, starter-prompt pill or backdrop blur in the place or the approval dialog", () => {
    for (const [path, name] of [...sources(here), ...sources(feature)]) {
      expect(readFileSync(path, "utf8"), name).not.toMatch(/backdrop-|Sparkle|starter/i)
    }
    const html = renderToStaticMarkup(<Place live={{} as never} />)
    expect(html).not.toMatch(/backdrop|sparkle|starter/i)
  })

  it("the right column is 320 px and the chat takes the rest", () => {
    expect(renderToStaticMarkup(<Place live={{} as never} />)).toContain("320px")
  })
})

describe("Chat", () => {
  it("S22: the empty state is one plain sentence with no starter-prompt pill", () => {
    const html = renderToStaticMarkup(<Chat providers={signedIn} />)
    expect(html).toContain("Ask why your PC is slow")
    expect(html).not.toContain("Why is my PC slow?")
    expect(html).not.toContain("rounded-full")
    const log = /aria-live="polite"[^>]*>(.*?)<\/div><form/s.exec(html)![1]
    expect(log).not.toMatch(/<button|<svg/)
  })

  it("signed out: the empty state sends Harry to Accounts and the message box is off", () => {
    const html = renderToStaticMarkup(<Chat providers={[{ id: "claude", signedIn: false, via: null }]} />)
    expect(html).toContain("Sign in with your Claude or ChatGPT plan")
    expect(html).toMatch(/<textarea[^>]*disabled=""/)
    expect(renderToStaticMarkup(<Chat providers={signedIn} />)).not.toMatch(/<textarea[^>]*disabled=""/)
  })

  it("the provider is a choice group and the message box is labelled", () => {
    const html = renderToStaticMarkup(<Chat providers={signedIn} />)
    expect(html).toContain('aria-label="AI provider"')
    expect(html).toContain('aria-label="Message"')
  })
})

describe("ChatLog", () => {
  it("a 2,000-character message wraps inside its bubble instead of widening the page", () => {
    const text = "x".repeat(2000)
    const html = renderToStaticMarkup(<ChatLog items={[{ kind: "user", text }]} onAnswer={() => {}} />)
    expect(html).toContain(text)
    expect(html).toContain("[overflow-wrap:anywhere]")
  })

  it("an assistant answer is plain text, a note is a quiet line, an error note is destructive", () => {
    const html = renderToStaticMarkup(
      <ChatLog items={[{ kind: "assistant", text: " Chrome is the main load. " }, { kind: "note", text: "Stopped." }, { kind: "note", text: "It failed.", error: true }]} onAnswer={() => {}} />,
    )
    expect(html).toContain("Chrome is the main load.")
    expect(html).toContain("Stopped.")
    expect(html).toMatch(/text-destructive[^>]*>It failed\./)
  })
})

describe("Levels and agents rows", () => {
  it("one row per editable area, each a Watch, Clean, Tune choice named for the area", () => {
    const html = renderToStaticMarkup(<LevelRows data={sampleLevels()} pending={null} onSet={() => {}} />)
    for (const a of ["Memory", "Storage", "CPU", "Tweaks"]) expect(html).toContain(`aria-label="${a} AI level"`)
    expect(html.match(/>Watch</g)).toHaveLength(4)
    expect(html).toContain("aria-pressed")
  })

  it("the pending area says it is waiting on the permission prompt", () => {
    expect(renderToStaticMarkup(<LevelRows data={sampleLevels()} pending="memory" onSet={() => {}} />)).toContain("Confirm in the permission prompt")
  })

  it("when the service is not answering every area is said to stay at Watch", () => {
    expect(renderToStaticMarkup(<LevelRows data={{ ...sampleLevels(), service: false }} pending={null} onSet={() => {}} />)).toContain("every area stays at Watch")
  })

  it("agents: Connected and Not installed are words, Connect is a button only for a found, unconnected agent", () => {
    const html = renderToStaticMarkup(<AgentRows rows={sampleAgents()} busy={null} notes={{}} onAsk={() => {}} />)
    expect(html).toContain("Connected")
    expect(html).toContain("Not installed")
    expect(html.match(/>Connect</g)).toHaveLength(1)
    expect(html).toContain("C:\\Users\\harry\\.codex\\config.toml")
  })
})
