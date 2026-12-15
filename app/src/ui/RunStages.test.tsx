import { describe, expect, it } from "vitest"
import { renderToStaticMarkup } from "react-dom/server"
import { RunStages, stagesAt, markStyle } from "./RunStages"

const items = [
  { id: "a", name: "Windows temp files" },
  { id: "b", name: "Browser caches" },
  { id: "c", name: "Shader caches" },
]
const stages = (index: number) => stagesAt(items, index, () => "1.2 GB", (_, s) => (s === "done" ? "Cleared" : s === "active" ? "Clearing" : ""))

describe("stagesAt", () => {
  it("S1: steps before the index are done, the index is active, the rest wait", () => {
    expect(stages(1).map((s) => s.state)).toEqual(["done", "active", "pending"])
  })
  it("S2: an index past the end marks every step done", () => {
    expect(stages(3).map((s) => s.state)).toEqual(["done", "done", "done"])
  })
})

describe("RunStages", () => {
  const html = renderToStaticMarkup(<RunStages label="What is being cleared" stages={stages(1)} hue="oklch(0.72 0.13 68)" />)
  it("S3: one list item per step with its state, only the active one marked as the current step", () => {
    expect(html.match(/<li/g)).toHaveLength(3)
    expect(html).toContain('data-state="done"')
    expect(html.match(/aria-current="step"/g)).toHaveLength(1)
    expect(html).toContain("Browser caches")
    expect(html).toContain("Clearing")
  })
  it("S4: names the list for assistive tech", () => {
    expect(html).toContain('aria-label="What is being cleared"')
  })
  it("S5: the dot of a failed step is the destructive colour, a waiting step has only a ring", () => {
    expect(markStyle("fail", "red").background).toBe("var(--destructive)")
    expect(markStyle("pending", "red")).toEqual({ borderColor: "var(--border)" })
    expect(markStyle("done", "red").opacity).toBe(0.55)
  })
})
