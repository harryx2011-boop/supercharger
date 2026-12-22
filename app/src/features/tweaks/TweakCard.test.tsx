import { describe, expect, it, vi } from "vitest"
import { renderToStaticMarkup } from "react-dom/server"

vi.mock("@tauri-apps/api/core", () => ({ isTauri: () => false, invoke: async () => null }))
vi.mock("@tauri-apps/plugin-opener", () => ({ openUrl: async () => {} }))

const { TweakCard } = await import("./TweakCard")
import type { Tweak } from "./queue"

const t: Tweak = {
  id: "menu-delay", name: "Faster menus", category: "Windows", what: "Menus open sooner when you hover them.", evidence: "proven",
  source: "https://learn.microsoft.com/", costs: ["More heat"], expert: false, needsAdmin: false, needsReboot: false, state: "off",
  odKey: "ReduceMenuDelay",
  steps: [
    { kind: "registry", target: "HKCU\\Control Panel\\Desktop", name: "MenuShowDelay", from: "400", to: "200" },
    { kind: "registry", target: "HKCU\\Control Panel\\Mouse", name: "MouseHoverTime", from: "400", to: "100" },
  ],
}

const html = (over: Partial<Parameters<typeof TweakCard>[0]> = {}) =>
  renderToStaticMarkup(<TweakCard t={t} queued={undefined} odSet={false} selected={false} onToggle={() => {}} onSteps={() => {}} {...over} />)

describe("TweakCard (v0.5 B5)", () => {
  it("shows the area category, the name, one line and the change line", () => {
    const h = html()
    expect(h).toContain("Windows")
    expect(h).toContain("Faster menus")
    expect(h).toContain("Menus open sooner when you hover them.")
    expect(h).toMatch(/MenuShowDelay.*400.*200/)
    expect(h).toContain("+1 more")
  })

  it("shows no cost chips on the card", () => {
    expect(html()).not.toContain("More heat")
  })

  it("shows the optimizerDuck marker only when told the sync set it", () => {
    expect(html()).not.toContain("optimizerDuck")
    expect(html({ odSet: true })).toContain("Set by optimizerDuck")
  })

  it("marks Expert entries and queued changes", () => {
    expect(html({ t: { ...t, expert: true } })).toContain("Expert")
    expect(html({ queued: true })).toContain("Will turn on")
  })
})
