import { afterEach, describe, expect, it, vi } from "vitest"
import { loadPlace, PLACE_KEY, savePlace } from "./lastPlace"

const store = (value: string | null) => {
  const set = vi.fn()
  vi.stubGlobal("localStorage", { getItem: (k: string) => (k === PLACE_KEY ? value : null), setItem: set })
  return set
}

afterEach(() => vi.unstubAllGlobals())

describe("last open place", () => {
  it("opens the place saved last time", () => {
    store("storage")
    expect(loadPlace()).toBe("storage")
  })

  it("the first launch and a stale id open Dashboard", () => {
    store(null)
    expect(loadPlace()).toBe("dashboard")
    store("tweaks")
    expect(loadPlace()).toBe("dashboard")
  })

  it("saves the id under sc.place", () => {
    const set = store(null)
    savePlace("gpu")
    expect(set).toHaveBeenCalledWith("sc.place", "gpu")
  })
})
