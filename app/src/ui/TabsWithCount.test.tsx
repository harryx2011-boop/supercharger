import { describe, expect, it } from "vitest"
import { renderToStaticMarkup } from "react-dom/server"
import { TabsWithCount, tabTarget } from "./TabsWithCount"

const tabs = [
  { id: "all", label: "All", count: 209 },
  { id: "gaming", label: "Gaming", count: 20 },
  { id: "windows", label: "Windows settings", count: 19, dividerBefore: true },
  { id: "history", label: "History" },
]
const render = (value = "gaming") => renderToStaticMarkup(<TabsWithCount tabs={tabs} value={value} onChange={() => {}} label="Optimize categories" />)

describe("tabTarget", () => {
  it("arrows wrap, Home and End jump, other keys are not the strip's", () => {
    expect(tabTarget("ArrowRight", 0, 4)).toBe(1)
    expect(tabTarget("ArrowRight", 3, 4)).toBe(0)
    expect(tabTarget("ArrowLeft", 0, 4)).toBe(3)
    expect(tabTarget("ArrowLeft", 2, 4)).toBe(1)
    expect(tabTarget("Home", 2, 4)).toBe(0)
    expect(tabTarget("End", 0, 4)).toBe(3)
    expect(tabTarget("Enter", 0, 4)).toBeNull()
    expect(tabTarget("ArrowRight", 0, 0)).toBeNull()
  })
})

describe("TabsWithCount", () => {
  it("is a named tablist of tabs, one selected", () => {
    const html = render()
    expect(html).toMatch(/role="tablist"/)
    expect(html).toContain('aria-label="Optimize categories"')
    expect(html.match(/role="tab"/g)).toHaveLength(4)
    expect(html.match(/aria-selected="true"/g)).toHaveLength(1)
  })

  it("roving tabindex: only the selected tab is a tab stop", () => {
    expect(render().match(/tabindex="0"/g)).toHaveLength(1)
    expect(render().match(/tabindex="-1"/g)).toHaveLength(3)
  })

  it("when no tab matches, the first one is the tab stop", () => {
    const html = render("nowhere")
    expect(html.match(/tabindex="0"/g)).toHaveLength(1)
    expect(html.indexOf('tabindex="0"')).toBeLessThan(html.indexOf("Gaming"))
  })

  it("counts are mono with equal-width digits; a tab without a count draws none", () => {
    const html = render()
    expect(html).toContain("209")
    expect(html).toContain("font-mono")
    expect(html.match(/tabular-nums/g)).toHaveLength(3)
  })

  it("a divider only before the tab that asks for one", () => {
    const html = render()
    expect(html.match(/data-divider/g)).toHaveLength(1)
    expect(html.indexOf("data-divider")).toBeLessThan(html.indexOf("Windows settings"))
    expect(html.indexOf("data-divider")).toBeGreaterThan(html.indexOf("Gaming"))
  })

  it("no animation: the selected underline just moves", () => {
    const html = render()
    expect(html).not.toMatch(/transition-all|animate-/)
    expect(html).toContain("focus-ring")
  })
})
