import { describe, expect, it } from "vitest"
import { renderToStaticMarkup } from "react-dom/server"
import { Section } from "./Section"

const render = () => renderToStaticMarkup(<Section title="Startup apps"><div>row one</div></Section>)

describe("Section", () => {
  it("a heading named by the section and the rows under it", () => {
    const html = render()
    expect(html).toMatch(/<h2[^>]*>Startup apps<\/h2>/)
    expect(html).toContain("row one")
    const id = /<h2 id="([^"]+)"/.exec(html)?.[1]
    expect(id).toBeTruthy()
    expect(html).toContain(`aria-labelledby="${id}"`)
  })

  it("the heading stands alone: no label, caption or mono text beside it", () => {
    const html = render()
    expect(html).not.toContain("font-mono")
    expect(html).not.toContain("uppercase")
    expect(html.match(/<h2/g)).toHaveLength(1)
    expect(html.replace(/<[^>]*>/g, "")).toBe("Startup appsrow one")
  })

  it("the list is ruled on top so the rows hang from one line", () => {
    expect(render()).toContain("border-t")
  })
})
