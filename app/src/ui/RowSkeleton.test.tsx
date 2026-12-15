import { describe, expect, it } from "vitest"
import { renderToStaticMarkup } from "react-dom/server"
import { RowSkeleton } from "./RowSkeleton"

describe("RowSkeleton", () => {
  it("draws five ruled rows by default and N when asked", () => {
    expect(renderToStaticMarkup(<RowSkeleton />).match(/data-skeleton-row/g)).toHaveLength(5)
    expect(renderToStaticMarkup(<RowSkeleton count={3} />).match(/data-skeleton-row/g)).toHaveLength(3)
  })

  it("rows are as tall as a real row and ruled", () => {
    const html = renderToStaticMarkup(<RowSkeleton count={1} />)
    expect(html).toContain("min-h-18")
    expect(html).toContain("border-b")
  })

  it("says it is loading to screen readers and shows no text", () => {
    const html = renderToStaticMarkup(<RowSkeleton />)
    expect(html).toMatch(/aria-busy="true"/)
    expect(html).toMatch(/role="status"/)
    expect(html).toMatch(/aria-label="Loading"/)
    expect(html.replace(/<[^>]*>/g, "")).toBe("")
  })

  it("pulses only when motion is allowed", () => {
    const html = renderToStaticMarkup(<RowSkeleton />)
    expect(html).toContain("motion-safe:animate-pulse")
    expect(html).not.toMatch(/(^|[ "])animate-pulse/)
  })
})
