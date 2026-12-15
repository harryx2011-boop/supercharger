import { describe, expect, it } from "vitest"
import { renderToStaticMarkup } from "react-dom/server"
import { SearchField, searchKey } from "./SearchField"

const render = (value = "") =>
  renderToStaticMarkup(<SearchField value={value} onChange={() => {}} placeholder="Search Latency tweaks" aria-label="Search Latency tweaks" />)

describe("searchKey", () => {
  it("Escape with text clears it; nothing else changes the text", () => {
    expect(searchKey("Escape", "mouse")).toBe("")
    expect(searchKey("Escape", "")).toBeNull()
    expect(searchKey("a", "mouse")).toBeNull()
  })
})

describe("SearchField", () => {
  it("is a 280 px search input with the given placeholder and name", () => {
    const html = render()
    expect(html).toContain('type="search"')
    expect(html).toContain('placeholder="Search Latency tweaks"')
    expect(html).toContain('aria-label="Search Latency tweaks"')
    expect(html).toContain("w-70")
  })

  it("no clear button while empty", () => {
    expect(render()).not.toContain("Clear search")
  })

  it("a clear button once it holds text", () => {
    const html = render("mouse")
    expect(html).toContain('aria-label="Clear search"')
    expect(html).toContain('value="mouse"')
  })

  it("square corners, focus ring", () => {
    const html = render()
    expect(html).toContain("rounded-sm")
    expect(html).toContain("focus-ring")
    expect(html).not.toContain("rounded-full")
  })
})
