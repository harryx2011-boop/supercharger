import { describe, expect, it } from "vitest"
import { cn } from "./utils"

const RUNGS = ["12", "14", "16", "20", "28", "36", "44", "56", "72"]

describe("cn", () => {
  it("keeps a type-rung size when a text colour follows it", () => {
    for (const rung of RUNGS) {
      expect(cn(`text-${rung}`, "font-semibold", "text-foreground")).toBe(`text-${rung} font-semibold text-foreground`)
    }
  })

  it("keeps a type-rung size when a text colour comes first", () => {
    expect(cn("text-muted-foreground", "text-14")).toBe("text-muted-foreground text-14")
  })

  it("lets a later size replace an earlier size", () => {
    expect(cn("text-14", "text-16")).toBe("text-16")
  })

  it("lets a later colour replace an earlier colour", () => {
    expect(cn("text-foreground", "text-muted-foreground")).toBe("text-muted-foreground")
  })
})
