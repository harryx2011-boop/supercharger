import { describe, expect, it } from "vitest"
import { renderToStaticMarkup } from "react-dom/server"
import { ApplyBar } from "./ApplyBar"

describe("ApplyBar frame", () => {
  it("open: shows its children in a labelled live region and takes input", () => {
    const html = renderToStaticMarkup(<ApplyBar open><p>2 changes waiting.</p></ApplyBar>)
    expect(html).toContain("2 changes waiting.")
    expect(html).toMatch(/role="region"/)
    expect(html).toMatch(/aria-label="Pending changes"/)
    expect(html).toMatch(/aria-live="polite"/)
    expect(html).toMatch(/data-open="true"/)
    expect(html).not.toMatch(/inert/)
  })

  it("closed: slid away and inert, so focus and clicks cannot reach it", () => {
    const html = renderToStaticMarkup(<ApplyBar open={false}><button>Apply</button></ApplyBar>)
    expect(html).toMatch(/data-open="false"/)
    expect(html).toMatch(/inert/)
  })

  it("the label can be changed for another place", () => {
    expect(renderToStaticMarkup(<ApplyBar open label="Pending GPU changes">x</ApplyBar>)).toContain('aria-label="Pending GPU changes"')
  })
})
