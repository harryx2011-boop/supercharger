import { describe, expect, it } from "vitest"
import { renderToStaticMarkup } from "react-dom/server"
import { Loaded, lastGood } from "./Loaded"

const noop = () => {}
const show = (res: Parameters<typeof Loaded<string[]>>[0]["res"]) =>
  renderToStaticMarkup(
    <Loaded res={res} what="the change history" reload={noop}>
      {(rows) => <p>{rows.join(",")}</p>}
    </Loaded>,
  )

describe("Loaded", () => {
  it("loading is ruled skeleton rows, not text", () => {
    const html = show(null)
    expect(html).toContain('aria-label="Loading"')
    expect(html).not.toContain("Reading")
  })

  it("live and sample data both reach the children", () => {
    expect(show({ kind: "live", data: ["a", "b"] })).toContain("a,b")
    expect(show({ kind: "sample", data: ["c"] })).toContain("c")
  })

  it("an error with no data is a one-line alert with Retry", () => {
    const html = show({ kind: "error", message: "service is down" })
    expect(html).toMatch(/role="alert"/)
    expect(html).toContain("Could not read the change history")
    expect(html).toContain("service is down")
    expect(html).toContain("Retry")
  })

  it("a command the backend has not built is a calm status, not an error", () => {
    const html = show({ kind: "unbuilt", name: "safety_list" })
    expect(html).toMatch(/role="status"/)
    expect(html).toContain("The change history arrives with the next Supercharger update.")
    expect(html).not.toMatch(/role="alert"/)
  })

  it("never draws a Sample data marker (the shell does)", () => {
    expect(show({ kind: "sample", data: ["x"] })).not.toContain("Sample data")
  })
})

describe("lastGood", () => {
  it("keeps the last data when a refresh fails, and takes new data when it arrives", () => {
    expect(lastGood(null, { kind: "live", data: 1 })).toBe(1)
    expect(lastGood(1, { kind: "error", message: "x" })).toBe(1)
    expect(lastGood(1, { kind: "unbuilt", name: "x" })).toBe(1)
    expect(lastGood(1, null)).toBe(1)
    expect(lastGood(1, { kind: "sample", data: 2 })).toBe(2)
    expect(lastGood(null, null)).toBeNull()
  })
})
