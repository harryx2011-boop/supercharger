import { describe, expect, it } from "vitest"
import { renderToStaticMarkup } from "react-dom/server"
import { StatusLine } from "./StatusLine"
import { Confirm } from "./Confirm"

describe("status line", () => {
  it("S10: it says what happened as a polite status and carries one action", () => {
    const html = renderToStaticMarkup(<StatusLine text="Deleted Sync Tool." action={{ label: "Undo", onClick: () => {} }} />)
    expect(html).toContain('role="status"')
    expect(html).toContain("Deleted Sync Tool.")
    expect(html).toContain(">Undo<")
  })

  it("S10: an Undo line that expires states its time and draws the running bar", () => {
    const html = renderToStaticMarkup(<StatusLine text="Removed 2 apps." action={{ label: "Undo", onClick: () => {} }} expires={{ ms: 8000, onExpire: () => {} }} />)
    expect(html).toContain('data-undo-ms="8000"')
    expect(html).toContain("scale-x-100")
  })

  it("S10: a plain line has no button and no bar", () => {
    const html = renderToStaticMarkup(<StatusLine text="Disabled." />)
    expect(html).not.toContain("<button")
    expect(html).not.toContain("data-undo-ms")
  })
})

describe("confirm", () => {
  it("S11: with nothing to ask it draws nothing, so no dialog is open by default", () => {
    expect(renderToStaticMarkup(<Confirm ask={null} onCancel={() => {}} onConfirm={() => {}} />)).toBe("")
  })
})
