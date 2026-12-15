/// <reference types="node" />
import { readdirSync, readFileSync } from "node:fs"
import { join } from "node:path"
import { fileURLToPath } from "node:url"
import { describe, expect, it } from "vitest"
import { renderToStaticMarkup } from "react-dom/server"
import { TooltipProvider } from "@/components/ui/tooltip"
import { PLACES } from "@/places/registry"
import { ShellView } from "./ShellView"

type Props = Partial<Parameters<typeof ShellView>[0]>
const render = (props: Props) =>
  renderToStaticMarkup(
    <TooltipProvider>
      <ShellView placeId="dashboard" source="live" error={null} expanded {...props} />
    </TooltipProvider>,
  )
const count = (html: string, text: string) => html.split(text).length - 1

describe("Shell markup", () => {
  it("S5: sample data shows the words 'Sample data' exactly once, whichever place is open", () => {
    for (const p of PLACES) expect(count(render({ placeId: p.id, source: "sample" }), "Sample data"), p.id).toBe(1)
  })

  it("S5: live data shows no marker", () => {
    for (const p of PLACES) expect(count(render({ placeId: p.id, source: "live" }), "Sample data"), p.id).toBe(0)
  })

  it("S5: a failed read is a plain error line, not a second marker", () => {
    const html = render({ source: "sample", error: "the service is not running" })
    expect(count(html, "Sample data")).toBe(1)
    expect(html).toContain("the service is not running")
    expect(html).toMatch(/role="alert"/)
    expect(count(render({ source: "live", error: "x" }), "Sample data")).toBe(0)
  })

  it("the title area holds the place name once as the h1 and its one sentence", () => {
    const dashboard = PLACES.find((p) => p.id === "dashboard")!
    const html = render({ placeId: "dashboard" })
    expect(html).toMatch(/<h1[^>]*>Dashboard<\/h1>/)
    expect(html).toContain(dashboard.blurb)
    expect(count(html, "<h1")).toBe(1)
  })

  it("critic 13: a place with no sentence draws no empty paragraph under its title", () => {
    const html = render({ placeId: "optimize" })
    expect(html).toMatch(/<h1[^>]*>Optimize<\/h1>/)
    expect(html).not.toMatch(/<\/h1><p/)
  })

  it("the rail is part of the shell and the open place is current", () => {
    expect(render({ placeId: "gpu" })).toMatch(/aria-current="page"[^>]*>[\s\S]*?GPU/)
  })

  it("renders the place body it is given inside a scrolling main", () => {
    const html = render({ children: <p>body text</p> })
    expect(html).toMatch(/<main[^>]*>[\s\S]*body text/)
  })
})

describe("banned parts", () => {
  const roots = ["../shell", "../ui", "../places"].map((r) => fileURLToPath(new URL(r, import.meta.url)))
  const files = (dir: string): string[] =>
    readdirSync(dir, { withFileTypes: true }).flatMap((e) =>
      e.isDirectory() ? files(join(dir, e.name)) : /\.(tsx?|css)$/.test(e.name) && !/\.test\./.test(e.name) ? [join(dir, e.name)] : [],
    )

  it("S22: no backdrop blur, no sparkle icon, no starter-prompt pill in the new layer", () => {
    for (const f of roots.flatMap(files)) {
      const src = readFileSync(f, "utf8")
      expect(src, f).not.toMatch(/backdrop-|Sparkle|starter/i)
    }
  })

  it("S22: the markup carries none either", () => {
    expect(render({ source: "sample" })).not.toMatch(/backdrop|sparkle|starter/i)
  })
})
