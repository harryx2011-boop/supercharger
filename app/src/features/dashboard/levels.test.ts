import { describe, expect, it } from "vitest"
import { dialFor, levelFor, levelLabel } from "./levels"

describe("performance levels", () => {
  it("S4: names the four levels and marks only surge", () => {
    expect(levelFor(0)).toEqual({ id: "quiet", name: "Quiet", surge: false })
    expect(levelFor(24)).toEqual({ id: "quiet", name: "Quiet", surge: false })
    expect(levelFor(25)).toEqual({ id: "balanced", name: "Balanced", surge: false })
    expect(levelFor(59)).toEqual({ id: "balanced", name: "Balanced", surge: false })
    expect(levelFor(60)).toEqual({ id: "max", name: "Max", surge: false })
    expect(levelFor(89)).toEqual({ id: "max", name: "Max", surge: false })
    expect(levelFor(90)).toEqual({ id: "surge", name: "Surge", surge: true })
    expect(levelFor(100)).toEqual({ id: "surge", name: "Surge", surge: true })
  })

  it("S5: puts the dial back on an applied level, inside that level's band", () => {
    for (const id of ["quiet", "balanced", "max", "surge"] as const) expect(levelFor(dialFor(id)).id).toBe(id)
    expect(dialFor(null)).toBe(50)
  })

  it("S6: labels the applied state with the time, or says nothing is applied", () => {
    expect(levelLabel(null, null)).toBe("Not applied yet")
    expect(levelLabel("max", new Date(2026, 10, 7, 14, 14).getTime() / 1000)).toMatch(/^Max applied 2:14/)
  })
})
