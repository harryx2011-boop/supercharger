import { describe, expect, it } from "vitest"
import { renderToStaticMarkup } from "react-dom/server"
import { Notice } from "./Notice"

describe("Notice", () => {
  it("error: an alert with the reason and one Retry button", () => {
    const html = renderToStaticMarkup(<Notice kind="error" message="The list could not be read." action={{ label: "Retry", onClick: () => {} }} />)
    expect(html).toMatch(/role="alert"/)
    expect(html).toContain("The list could not be read.")
    expect(html.match(/<button/g)).toHaveLength(1)
    expect(html).toContain("Retry")
  })

  it("empty: a status message with its Clear search button", () => {
    const html = renderToStaticMarkup(<Notice kind="empty" message={'No tweaks match "zzz".'} action={{ label: "Clear search", onClick: () => {} }} />)
    expect(html).toMatch(/role="status"/)
    expect(html).toContain("Clear search")
  })

  it("the action is optional", () => {
    const html = renderToStaticMarkup(<Notice kind="empty" message="Nothing here." />)
    expect(html).not.toContain("<button")
  })

  it("sits in a ruled row-height line, not a card", () => {
    const html = renderToStaticMarkup(<Notice kind="empty" message="Nothing here." />)
    expect(html).toContain("min-h-18")
    expect(html).toContain("border-b")
    expect(html).not.toMatch(/rounded/)
  })
})
