import { describe, expect, it } from "vitest"
import { isToggleKey, readPref } from "./railRules"

const key = (over: Partial<{ key: string; ctrlKey: boolean; metaKey: boolean; altKey: boolean; shiftKey: boolean }> = {}) => ({
  key: "b",
  ctrlKey: true,
  metaKey: false,
  altKey: false,
  shiftKey: false,
  ...over,
})

describe("rail rules", () => {
  it("follows the window width until Harry toggles it; only a saved value overrides", () => {
    expect(readPref(null)).toBeNull()
    expect(readPref("junk")).toBeNull()
    expect(readPref("expanded")).toBe(true)
    expect(readPref("collapsed")).toBe(false)
  })

  it("Ctrl+B or Cmd+B toggles it, but not while typing or with other modifiers", () => {
    expect(isToggleKey(key(), "BODY", false)).toBe(true)
    expect(isToggleKey(key({ ctrlKey: false, metaKey: true, key: "B" }), "BODY", false)).toBe(true)
    expect(isToggleKey(key(), "INPUT", false)).toBe(false)
    expect(isToggleKey(key(), "TEXTAREA", false)).toBe(false)
    expect(isToggleKey(key(), "DIV", true)).toBe(false)
    expect(isToggleKey(key({ shiftKey: true }), "BODY", false)).toBe(false)
    expect(isToggleKey(key({ altKey: true }), "BODY", false)).toBe(false)
    expect(isToggleKey(key({ key: "c" }), "BODY", false)).toBe(false)
    expect(isToggleKey(key({ ctrlKey: false }), "BODY", false)).toBe(false)
  })
})
