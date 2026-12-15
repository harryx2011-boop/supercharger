import { describe, expect, it } from "vitest"
import { renderToStaticMarkup } from "react-dom/server"
import { PROVIDERS, type Provider } from "@/features/ai/api"
import { AccountRow, AccountRows, accountLine } from "./Accounts"

const claude = PROVIDERS[0]
const chatgpt = PROVIDERS[1]
const signed = (extra: Partial<Provider> = {}): Provider => ({ id: "claude", signedIn: true, via: "subscription", email: "harry@example.com", plan: "max", ...extra })
const row = (meta = claude, p?: Provider) => renderToStaticMarkup(<AccountRow meta={meta} p={p} onChange={() => {}} />)

describe("Accounts", () => {
  it("S21 and security-9: a signed-out row offers the unofficial sign-in and the API key, and no Cancel", () => {
    const html = row(claude, { id: "claude", signedIn: false, via: null })
    expect(html).toContain(">Sign in (unofficial)<")
    expect(html).toContain("Use an API key")
    expect(html).not.toContain(">Cancel<")
    expect(html).toContain("Not signed in.")
    expect(html).toContain("unofficial sign-in")
  })

  it("S21: while a browser sign-in waits the row says Finish signing in in your browser, shows Cancel, and hides Sign in and the key button", () => {
    const html = renderToStaticMarkup(
      <AccountRow meta={claude} p={{ id: "claude", signedIn: false, via: null }} onChange={() => {}} start={{ phase: "waiting", error: null, seq: 1 }} />,
    )
    expect(html).toContain("Finish signing in in your browser")
    expect(html).toContain(">Cancel<")
    expect(html).not.toContain(">Sign in (unofficial)<")
    expect(html).not.toContain("Use an API key")
  })

  it("S21: a cancelled sign-in shows no error line; a failed one does", () => {
    const off = { id: "claude", signedIn: false, via: null } as const
    const cancelled = renderToStaticMarkup(<AccountRow meta={claude} p={off} onChange={() => {}} start={{ phase: "idle", error: null, seq: 1 }} />)
    expect(cancelled).not.toContain('role="alert"')
    const failed = renderToStaticMarkup(<AccountRow meta={claude} p={off} onChange={() => {}} start={{ phase: "idle", error: "A sign-in is already open in your browser. Finish it there.", seq: 1 }} />)
    expect(failed).toContain('role="alert"')
    expect(failed).toContain("Finish it there.")
  })

  it("a signed-in row says Signed in as the account and the plan, and offers Sign out", () => {
    const html = row(claude, signed())
    expect(html).toContain("Signed in as harry@example.com, Max plan with the unofficial sign-in.")
    expect(html).toContain(">Sign out<")
    expect(html).not.toContain(">Sign in (unofficial)<")
  })

  it("a free ChatGPT plan says so in words", () => {
    expect(accountLine(chatgpt, signed({ id: "chatgpt", plan: "free" }))).toMatch(/^Free plan/)
    expect(accountLine(chatgpt, signed({ id: "chatgpt", plan: "free" }))).toContain("cannot answer")
  })

  it("an API key row says Using your API key and has no extra key button", () => {
    const html = row(claude, signed({ via: "api_key" }))
    expect(html).toContain("Using your API key.")
    expect(html).not.toContain("Use an API key")
  })

  it("a 60-character account name wraps instead of pushing the Sign out button off the row", () => {
    const html = row(claude, signed({ email: `${"a".repeat(60)}@example.com` }))
    expect(html).toContain("a".repeat(60))
    expect(html).toContain("[overflow-wrap:anywhere]")
    expect(html).toContain(">Sign out<")
  })

  it("loading is skeleton rows; the rows draw no card and no pill", () => {
    const loading = renderToStaticMarkup(<AccountRows res={null} reload={() => {}} />)
    expect(loading).toContain('aria-label="Loading"')
    const html = renderToStaticMarkup(<AccountRows res={{ kind: "sample", data: { providers: [signed()] } }} reload={() => {}} />)
    expect(html).not.toMatch(/rounded-full|backdrop|Sample data/)
    expect(html.match(/border-b/g)!.length).toBeGreaterThanOrEqual(2)
  })

  it("an error with no data is one alert line with Retry", () => {
    const html = renderToStaticMarkup(<AccountRows res={{ kind: "error", message: "service is down" }} reload={() => {}} />)
    expect(html).toMatch(/role="alert"/)
    expect(html).toContain("Retry")
  })
})
