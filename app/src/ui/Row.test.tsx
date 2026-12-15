import { describe, expect, it } from "vitest"
import { renderToStaticMarkup } from "react-dom/server"
import { Row, rowColumns } from "./Row"

const base = { title: "Turn off mouse acceleration", sentence: "The cursor moves the same distance for the same hand movement." }
const render = (props: Partial<Parameters<typeof Row>[0]> = {}) => renderToStaticMarkup(<Row {...base} {...props} />)

describe("rowColumns", () => {
  it("a flexible text column, the fixed middle columns, then the control", () => {
    expect(rowColumns([270, 72])).toBe("minmax(0,1fr) 270px 72px auto")
    expect(rowColumns()).toBe("minmax(0,1fr) auto")
  })
})

describe("Row", () => {
  it("shows the title and one sentence", () => {
    const html = render()
    expect(html).toContain(base.title)
    expect(html).toContain(base.sentence)
    expect(html).toContain("text-16")
    expect(html).toContain("font-semibold")
  })

  it("ruled, 72 px minimum, no card box", () => {
    const html = render()
    expect(html).toContain("min-h-18")
    expect(html).toContain("border-b")
    expect(html).not.toMatch(/rounded/)
  })

  it("middle columns take their widths; they stack under the sentence below a container width", () => {
    const html = render({ columns: [{ width: 270, children: "MouseSpeed 1 → 0" }, { width: 72, children: "Low" }] })
    expect(html).toContain("MouseSpeed 1 → 0")
    expect(html).toContain("--cols:minmax(0,1fr) 270px 72px auto")
    expect(html).toContain("@container")
    expect(html).toContain("@min-[820px]")
  })

  it("the trailing control sits in the row", () => {
    expect(render({ control: <button>On</button> })).toContain("<button>On</button>")
  })

  it("without onToggle the row is not expandable", () => {
    const html = render({ detail: <p>steps</p> })
    expect(html).not.toContain("aria-expanded")
    expect(html).not.toContain("steps")
  })

  it("collapsed: aria-expanded false and no detail", () => {
    const html = render({ onToggle: () => {}, expanded: false, detail: <p>steps</p> })
    expect(html).toContain('aria-expanded="false"')
    expect(html).not.toContain("steps")
  })

  it("expanded: aria-expanded true and the detail it controls", () => {
    const html = render({ onToggle: () => {}, expanded: true, detail: <p>steps</p> })
    expect(html).toContain('aria-expanded="true"')
    const id = /aria-controls="([^"]+)"/.exec(html)?.[1]
    expect(id).toBeTruthy()
    expect(html).toContain(`id="${id}"`)
    expect(html).toContain("steps")
  })

  it("disabled and pending are marked for the caller and the styles", () => {
    expect(render({ disabled: true })).toContain('data-disabled="true"')
    expect(render({ pending: true })).toContain('data-pending="true"')
    expect(render()).not.toContain("data-disabled")
    expect(render()).not.toContain("data-pending")
  })
})
