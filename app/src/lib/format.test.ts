import { describe, expect, it } from "vitest"
import { bytes, duration, rate } from "./format"

describe("format", () => {
  it("rates read as KB/s or MB/s, and a missing rate as a dash", () => {
    expect(rate(840_000)).toBe("840 KB/s")
    expect(rate(12_340_000)).toBe("12.3 MB/s")
    expect(rate(0)).toBe("0 KB/s")
    expect(rate(null)).toBe("—")
  })

  it("uptime reads as days and hours, or hours and minutes under a day", () => {
    expect(duration(3 * 86400 + 5 * 3600 + 59)).toBe("3 d 5 h")
    expect(duration(2 * 3600 + 7 * 60)).toBe("2 h 7 min")
    expect(duration(null)).toBe("—")
  })

  it("sizes read as MB under 1 GB, GB above, TB from 1 TB, and a missing size as a dash", () => {
    expect(bytes(512 * 1024 ** 2)).toBe("512 MB")
    expect(bytes(4.25 * 1024 ** 3)).toBe("4.3 GB")
    expect(bytes(2 * 1024 ** 4)).toBe("2.0 TB")
    expect(bytes(null)).toBe("—")
  })
})
