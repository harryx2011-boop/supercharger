import { describe, expect, it } from "vitest"
import { renderToStaticMarkup } from "react-dom/server"
import { Button } from "./Button"

describe("Button", () => {
  it("is a plain button that never submits a form, outline by default", () => {
    const html = renderToStaticMarkup(<Button>Retry</Button>)
    expect(html).toContain('type="button"')
    expect(html).toContain("border-line-ctl")
    expect(html).not.toContain("bg-primary")
  })

  it("action is the yellow one, plain text is muted with no border", () => {
    expect(renderToStaticMarkup(<Button variant="action">Apply 2 changes</Button>)).toContain("bg-primary")
    const text = renderToStaticMarkup(<Button variant="text">Discard</Button>)
    expect(text).toContain("text-muted-foreground")
    expect(text).not.toContain("border-line-ctl")
  })

  it("4 px corners, press scale and keyboard focus ring", () => {
    const html = renderToStaticMarkup(<Button>Clear search</Button>)
    expect(html).toContain("rounded-sm")
    expect(html).not.toMatch(/rounded-(lg|full)/)
    expect(html).toContain("press")
    expect(html).toContain("focus-ring")
  })

  it("passes disabled and extra classes through", () => {
    const html = renderToStaticMarkup(<Button disabled className="ml-auto">Apply</Button>)
    expect(html).toMatch(/disabled=""/)
    expect(html).toContain("ml-auto")
  })
})
