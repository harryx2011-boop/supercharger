import { describe, expect, it } from "vitest"
import { renderToStaticMarkup } from "react-dom/server"
import { RiskFilter } from "./RiskFilter"

const options = [
  { id: "any", label: "Any risk" },
  { id: "low", label: "Low" },
  { id: "medium", label: "Medium" },
]
const render = (value = "any", opts = options) => renderToStaticMarkup(<RiskFilter options={opts} value={value} onChange={() => {}} />)

describe("RiskFilter", () => {
  it("is a named group with one button per option the caller passed", () => {
    const html = render()
    expect(html).toMatch(/role="group"/)
    expect(html).toContain('aria-label="Risk"')
    expect(html.match(/<button/g)).toHaveLength(3)
    expect(html).not.toContain("High")
    expect(render("any", [...options, { id: "high", label: "High" }])).toContain("High")
  })

  it("only the chosen option is pressed", () => {
    const html = render("low")
    expect(html.match(/aria-pressed="true"/g)).toHaveLength(1)
    expect(html.match(/aria-pressed="false"/g)).toHaveLength(2)
    expect(html).toMatch(/aria-pressed="true"[^>]*>Low</)
  })

  it("square corners, focus ring, no pill", () => {
    const html = render()
    expect(html).toContain("rounded-sm")
    expect(html).toContain("focus-ring")
    expect(html).not.toContain("rounded-full")
  })
})
