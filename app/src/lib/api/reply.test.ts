import { describe, expect, it } from "vitest"
import { DECLINED, failText } from "./reply"

describe("failure text", () => {
  it("a declined Windows prompt reads in words, whether it came back as ok:false or an error", () => {
    expect(failText("cancelled", "Windows refused the change.")).toBe(DECLINED)
    expect(DECLINED).toBe("You said no to the Windows prompt, so nothing changed.")
    expect(failText("Access is denied", "x")).toBe("Access is denied")
    expect(failText(undefined, "Windows refused the change.")).toBe("Windows refused the change.")
  })
})
