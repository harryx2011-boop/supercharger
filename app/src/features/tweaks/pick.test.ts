import { describe, expect, it } from "vitest"
import { keepPicked } from "./pick"
import type { Tweak } from "./queue"

const tweak = (id: string): Tweak => ({
  id, name: id, category: "Windows", what: "", evidence: "proven", source: "", costs: [], expert: false, needsAdmin: false, needsReboot: false, state: "off",
})

describe("the picked card follows the filter", () => {
  const shown = [tweak("a"), tweak("b")]

  it("keeps a pick that is still on screen", () => {
    expect(keepPicked("a", shown)).toBe("a")
  })

  it("drops a pick the filter hides, so clearing the filter does not bring its panel back", () => {
    expect(keepPicked("c", shown)).toBeNull()
    expect(keepPicked("a", [])).toBeNull()
  })

  it("has nothing to keep when nothing was picked", () => {
    expect(keepPicked(null, shown)).toBeNull()
  })
})
