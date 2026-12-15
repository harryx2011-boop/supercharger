import { describe, expect, it } from "vitest"
import { renderToStaticMarkup } from "react-dom/server"
import { TooltipProvider } from "@/components/ui/tooltip"
import { PLACES } from "@/places/registry"
import { Rail } from "./Rail"

const render = (current: string, expanded: boolean) =>
  renderToStaticMarkup(<TooltipProvider><Rail current={current} expanded={expanded} /></TooltipProvider>)

describe("Rail", () => {
  it("S2: marks only the open place with aria-current and gives it the tab stop", () => {
    const html = render("storage", true)
    expect(html.match(/aria-current="page"/g)).toHaveLength(1)
    expect(html).toMatch(/aria-current="page"[^>]*>[\s\S]*?Storage/)
    expect(html.match(/tabindex="0"/g)).toHaveLength(1)
    expect(html.match(/tabindex="-1"/g)).toHaveLength(PLACES.length - 1)
  })

  it("S1: lists all nine places in order, with the labels as text when wide", () => {
    const html = render("dashboard", true)
    const at = PLACES.map((p) => html.indexOf(`>${p.label}</span>`))
    expect(at.every((i) => i > 0)).toBe(true)
    expect([...at].sort((a, b) => a - b)).toEqual(at)
  })

  it("S1: three groups, divided by two hairlines", () => {
    expect(render("dashboard", true).match(/data-rail-group/g)).toHaveLength(3)
  })

  it("icons only when narrow: no label text, each button keeps its label as aria-label", () => {
    const html = render("memory", false)
    for (const p of PLACES) {
      expect(html).not.toContain(`>${p.label}</span>`)
      expect(html).toContain(`aria-label="${p.label}"`)
    }
  })

  it("icons only: the open-place dot sits at the row edge, clear of the centred icon", () => {
    expect(render("memory", false)).toMatch(/data-rail-dot="true" class="[^"]*left-0\.5/)
    expect(render("memory", true)).toMatch(/data-rail-dot="true" class="[^"]*left-2/)
  })

  it("a keyboard focus ring is on every row", () => {
    expect(render("dashboard", true).match(/focus-ring/g)!.length).toBeGreaterThanOrEqual(PLACES.length)
  })
})
