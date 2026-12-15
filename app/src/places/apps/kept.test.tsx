import { describe, expect, it } from "vitest"
import { renderToStaticMarkup } from "react-dom/server"
import { keepLast, KeptList } from "./kept"

const retry = () => {}
const rows = (d: string[]) => <p>rows {d.length}</p>

describe("kept data", () => {
  it("S6: the first read shows loading and nothing else", () => {
    expect(keepLast<string[]>(null, null)).toEqual({ data: null, error: null, unbuilt: false, loading: true })
  })

  it("S6: a failed refresh keeps the last good rows and carries the reason", () => {
    const k = keepLast(["a", "b"], { kind: "error", message: "service stopped" })
    expect(k.data).toEqual(["a", "b"])
    expect(k.error).toBe("service stopped")
    expect(k.loading).toBe(false)
  })

  it("S6: a command the backend has not built is calm only while there is no data", () => {
    expect(keepLast<string[]>(null, { kind: "unbuilt", name: "x" }).unbuilt).toBe(true)
    expect(keepLast(["a"], { kind: "unbuilt", name: "x" }).unbuilt).toBe(false)
  })

  it("S6: the list draws skeleton rows while loading", () => {
    const html = renderToStaticMarkup(
      <KeptList kept={keepLast<string[]>(null, null)} what="running apps" onRetry={retry}>
        {rows}
      </KeptList>,
    )
    expect(html).toContain('aria-label="Loading"')
  })

  it("S6: a failed first read shows the reason and Retry", () => {
    const html = renderToStaticMarkup(
      <KeptList kept={keepLast<string[]>(null, { kind: "error", message: "boom" })} what="running apps" onRetry={retry}>
        {rows}
      </KeptList>,
    )
    expect(html).toContain("Could not read running apps: boom")
    expect(html).toContain(">Retry<")
  })

  it("S6: a failed refresh keeps the rows and says so above them", () => {
    const html = renderToStaticMarkup(
      <KeptList kept={keepLast(["a", "b"], { kind: "error", message: "boom" })} what="running apps" onRetry={retry}>
        {rows}
      </KeptList>,
    )
    expect(html).toContain("Could not refresh running apps: boom")
    expect(html).toContain("rows 2")
  })
})
