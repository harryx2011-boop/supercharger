import { describe, expect, it } from "vitest"
import { costWords, sourceLabel, stepLines, undoSentence } from "./detail"
import { catalog } from "./testData"

const t = catalog()[1]

describe("optimize row detail", () => {
  it("S15: a registry path is printed once for the steps under it, then each step with its old and new value", () => {
    const lines = stepLines([
      { kind: "registry", target: "HKCU\\Control Panel\\Keyboard", name: "KeyboardDelay", from: "1", to: "0" },
      { kind: "registry", target: "HKCU\\Control Panel\\Keyboard", name: "KeyboardSpeed", from: "31", to: "31" },
      { kind: "service", target: "SysMain", name: "Start", from: "Automatic", to: "Disabled" },
    ])
    expect(lines).toEqual([
      { type: "target", text: "HKCU\\Control Panel\\Keyboard" },
      { type: "step", name: "KeyboardDelay", from: "1", to: "0" },
      { type: "step", name: "KeyboardSpeed", from: "31", to: "31" },
      { type: "target", text: "SysMain" },
      { type: "step", name: "Start", from: "Automatic", to: "Disabled" },
    ])
    expect(stepLines(undefined)).toEqual([])
  })

  it("S15: the sentence says what turning it off does and when the change shows", () => {
    expect(undoSentence({ ...t, costs: [], needsReboot: false })).toBe("Turning it off puts the old values back.")
    expect(undoSentence({ ...t, costs: ["Needs sign-out"], needsReboot: false })).toBe(
      "Turning it off puts the old values back. The change shows after you sign out of Windows and back in.",
    )
    expect(undoSentence({ ...t, costs: [], needsReboot: true })).toBe("Turning it off puts the old values back. The change shows after you restart Windows.")
  })

  it("cost words under the change line: the backend's costs, plus a restart when only the flag says so", () => {
    expect(costWords({ ...t, costs: ["No instant replays"], needsReboot: false })).toEqual(["No instant replays"])
    expect(costWords({ ...t, costs: [], needsReboot: true })).toEqual(["Needs restart"])
    expect(costWords({ ...t, costs: ["Needs reboot"], needsReboot: true })).toEqual(["Needs reboot"])
    expect(costWords({ ...t, costs: [], needsReboot: false })).toEqual([])
  })

  it("the source link reads as who made it: the host and path without the scheme", () => {
    expect(sourceLabel("https://github.com/ChrisTitusTech/winutil")).toBe("github.com/ChrisTitusTech/winutil")
    expect(sourceLabel("https://example.com/")).toBe("example.com")
    expect(sourceLabel("not a url")).toBe("not a url")
  })
})
