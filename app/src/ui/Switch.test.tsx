import { describe, expect, it } from "vitest"
import { renderToStaticMarkup } from "react-dom/server"
import { Switch } from "./Switch"

const render = (props: Partial<Parameters<typeof Switch>[0]> = {}) =>
  renderToStaticMarkup(<Switch checked={false} onCheckedChange={() => {}} label="Turn off mouse acceleration" {...props} />)

describe("Switch", () => {
  it("is a switch named by its label, off by default", () => {
    const html = render()
    expect(html).toMatch(/role="switch"/)
    expect(html).toMatch(/aria-checked="false"/)
    expect(html).toContain('aria-label="Turn off mouse acceleration"')
  })

  it("on: aria-checked true", () => {
    expect(render({ checked: true })).toMatch(/aria-checked="true"/)
  })

  it("pending: a queued change is marked so it can be drawn outlined", () => {
    expect(render({ pending: true })).toMatch(/data-pending="true"/)
    expect(render()).not.toMatch(/data-pending="true"/)
  })

  it("disabled: the control cannot be pressed", () => {
    expect(render({ disabled: true })).toMatch(/disabled=""/)
  })

  it("keyboard focus ring and a 40 x 32 hit area", () => {
    const html = render()
    expect(html).toContain("focus-ring")
    expect(html).toContain("hit-area")
  })

  it("square corners from the radius tokens, never a pill", () => {
    expect(render()).toContain("rounded-sm")
    expect(render()).not.toContain("rounded-full")
  })
})
