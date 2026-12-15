import { describe, expect, it } from "vitest"
import { CATEGORIES } from "./categories"
import type { Junk } from "./api"
import { SUGGESTIONS, SUGGEST_MIN_BYTES, applyFreed, closeUp, driveStatus, factFor, fallbackCategories, figureOf, findingFor, inOrder, layoutBar, motionPlan, pickSuggestion, previewItems, previewTotal, statusView, totalText } from "./storageCard"

const GB = 1024 ** 3
const c = (id: string, bytes: number) => ({ id, bytes })
const total = (segs: { cols: number }[]) => segs.reduce((a, s) => a + s.cols, 0)

describe("layoutBar", () => {
  it("S17: gives each category columns in proportion to its bytes, left to right", () => {
    const segs = layoutBar([c("apps", 600), c("games", 300), c("other", 100)], 1000, 100)
    expect(segs).toEqual([
      { id: "apps", start: 0, cols: 60 },
      { id: "games", start: 60, cols: 30 },
      { id: "other", start: 90, cols: 10 },
    ])
  })

  it("S17: lights only the used share of the drive; the rest stays free", () => {
    const segs = layoutBar([c("apps", 250), c("games", 250)], 1000, 80)
    expect(total(segs)).toBe(40)
  })

  it("S17: rounds so the columns add up to the used share exactly", () => {
    const segs = layoutBar([c("apps", 333), c("games", 333), c("other", 334)], 1000, 64)
    expect(total(segs)).toBe(64)
    for (let i = 1; i < segs.length; i++) expect(segs[i].start).toBe(segs[i - 1].start + segs[i - 1].cols)
  })

  it("S17: never gives a category with bytes zero columns", () => {
    const segs = layoutBar([c("apps", 999_000), c("music", 1), c("other", 2)], 1_000_000, 50)
    expect(segs.map((s) => s.cols)).toEqual([48, 1, 1])
    expect(total(segs)).toBe(50)
  })

  it("S17: still shows tiny categories on a nearly empty drive", () => {
    const segs = layoutBar([c("apps", 1), c("music", 1), c("other", 1)], 1e12, 64)
    expect(segs.map((s) => s.cols)).toEqual([1, 1, 1])
  })

  it("S17: drops empty categories and fits a sum larger than the drive into the bar", () => {
    expect(layoutBar([c("apps", 0), c("games", 10)], 100, 10)).toEqual([{ id: "games", start: 0, cols: 1 }])
    expect(total(layoutBar([c("apps", 900), c("games", 600)], 1000, 64))).toBe(64)
  })

  it("S17: draws nothing for an empty drive or a bar with no columns", () => {
    expect(layoutBar([c("apps", 10)], 0, 64)).toEqual([])
    expect(layoutBar([c("apps", 10)], 100, 0)).toEqual([])
    expect(layoutBar([], 100, 64)).toEqual([])
  })
})

describe("inOrder", () => {
  it("S17: lists every category in the card's order, missing ones at 0 bytes", () => {
    const out = inOrder([c("caches", 5), c("apps", 7), c("nonsense", 9)])
    expect(out.map((o) => o.id)).toEqual(CATEGORIES.map((k) => k.id))
    expect(out.find((o) => o.id === "apps")!.bytes).toBe(7)
    expect(out.find((o) => o.id === "games")!.bytes).toBe(0)
  })
})

describe("factFor", () => {
  it("S17: says the category's share of the scanned space and what it holds", () => {
    const caches = CATEGORIES.find((k) => k.id === "caches")!
    expect(factFor("caches", 46.8 * GB, 357.8 * GB)).toBe(`13% · ${caches.blurb}`)
  })

  it("S17: says under 1% for a sliver, and none found for an empty category", () => {
    expect(factFor("music", 1, 1000 * GB)).toMatch(/^Under 1% · /)
    expect(factFor("music", 0, 1000 * GB)).toMatch(/^None found · /)
  })

  it("S17: every category has a label, an icon, a colour and a fact", () => {
    for (const k of CATEGORIES) {
      expect(k.label, k.id).toBeTruthy()
      expect(k.icon, k.id).toBeTruthy()
      expect(k.color, k.id).toMatch(/^oklch\(/)
      expect(k.blurb, k.id).toMatch(/\.$/)
      expect(k.blurb.length, k.id).toBeLessThanOrEqual(46)
    }
    expect(new Set(CATEGORIES.map((k) => k.color)).size).toBe(CATEGORIES.length)
  })
})

describe("pickSuggestion", () => {
  it("S18: suggests whichever of Caches and the Recycle Bin frees more", () => {
    expect(pickSuggestion([c("caches", 4 * GB), c("recycleBin", 9 * GB), c("videos", 90 * GB)])).toEqual(c("recycleBin", 9 * GB))
    expect(pickSuggestion([c("caches", 4 * GB), c("recycleBin", 2 * GB)])).toEqual(c("caches", 4 * GB))
  })

  it("S18: suggests nothing when both are under the threshold or missing", () => {
    expect(pickSuggestion([c("caches", SUGGEST_MIN_BYTES - 1), c("recycleBin", 10)])).toBeNull()
    expect(pickSuggestion([c("videos", 90 * GB)])).toBeNull()
  })
})

describe("SUGGESTIONS", () => {
  it("S18: Clear caches runs the cache cleanups that need no admin; Empty Recycle Bin runs the bin's", () => {
    expect(SUGGESTIONS.caches.action).toBe("Clear caches")
    expect(SUGGESTIONS.caches.junk).toEqual(["user_temp", "browser_cache", "shader_cache", "thumbnails"])
    expect(SUGGESTIONS.recycleBin.action).toBe("Empty Recycle Bin")
    expect(SUGGESTIONS.recycleBin.junk).toEqual(["recycle_bin"])
    expect(SUGGESTIONS.caches.line(28.6 * GB)).toBe("Caches take 28.6 GB. Clearing cannot be undone; apps rebuild them.")
    expect(SUGGESTIONS.recycleBin.line(31.4 * GB)).toBe("The Recycle Bin holds 31.4 GB you already deleted. Emptying cannot be undone.")
  })
})

describe("applyFreed", () => {
  it("S18: a cleared Recycle Bin leaves the bar and the rest closes up", () => {
    const cats = [c("apps", 600), c("recycleBin", 300), c("other", 100)]
    const segs = layoutBar(applyFreed(cats, { recycleBin: 300 }), 1000, 100)
    expect(segs).toEqual([
      { id: "apps", start: 0, cols: 60 },
      { id: "other", start: 60, cols: 10 },
    ])
  })

  it("S18: never takes a category below zero", () => {
    expect(applyFreed([c("caches", 5)], { caches: 9 })).toEqual([c("caches", 0)])
  })
})

const drive = (usedGB: number, totalGB = 1000) => ({ mount: "C:", label: "Windows", fs: "NTFS", totalBytes: totalGB * GB, freeBytes: (totalGB - usedGB) * GB })

describe("findingFor", () => {
  const cats = inOrder([c("apps", 60 * GB), c("games", 170 * GB), c("videos", 70 * GB), c("music", 0)])

  it("S17: states the category's rank and its share of what is used, not what it holds", () => {
    expect(findingFor("games", cats)).toBe("Largest, 57% of what is used.")
    expect(findingFor("videos", cats)).toBe("2nd largest, 23% of what is used.")
    expect(findingFor("apps", cats)).toBe("3rd largest, 20% of what is used.")
  })

  it("S17: says under 1% for a sliver and none found for an empty category", () => {
    expect(findingFor("music", cats)).toBe("None found on this drive.")
    expect(findingFor("documents", [c("documents", 1), c("apps", 1000 * GB)])).toBe("2nd largest, under 1% of what is used.")
  })
})

describe("driveStatus", () => {
  it("S18: rest state states the free space on the drive", () => {
    expect(driveStatus(drive(588))).toBe("412.0 GB free on C:")
    expect(driveStatus(drive(10))).toBe("990.0 GB free on C:")
  })

  it("S18: a drive that is 90% full or more says so first, as a word", () => {
    expect(driveStatus(drive(990))).toBe("Almost full. 10.0 GB free on C:")
    expect(driveStatus(drive(900))).toBe("Almost full. 100.0 GB free on C:")
    expect(driveStatus(drive(899))).toBe("101.0 GB free on C:")
  })
})

describe("preview of the one action", () => {
  const junk: Junk[] = [
    { id: "user_temp", name: "Your temp files", bytes: 3 * GB, needsAdmin: false, detail: "" },
    { id: "windows_temp", name: "Windows temp files", bytes: 9 * GB, needsAdmin: true, detail: "" },
    { id: "shader_cache", name: "Shader caches", bytes: 11 * GB, needsAdmin: false, detail: "" },
    { id: "recycle_bin", name: "Recycle Bin", bytes: 2 * GB, needsAdmin: false, detail: "" },
  ]

  it("S18: lists only the items this action clears, the biggest first", () => {
    expect(previewItems("caches", junk).map((j) => j.id)).toEqual(["shader_cache", "user_temp"])
    expect(previewItems("recycleBin", junk).map((j) => j.id)).toEqual(["recycle_bin"])
  })

  it("S18: the total follows the ticked items, so the yellow button can say what it frees", () => {
    const items = previewItems("caches", junk)
    expect(previewTotal(items, new Set(["shader_cache", "user_temp"]))).toBe(14 * GB)
    expect(previewTotal(items, new Set(["user_temp"]))).toBe(3 * GB)
    expect(previewTotal(items, new Set())).toBe(0)
  })
})

describe("closeUp", () => {
  const before = layoutBar([c("apps", 600), c("caches", 300), c("other", 100)], 1000, 100)

  it("S18: a category that left the bar drops its columns", () => {
    const after = layoutBar([c("apps", 600), c("caches", 0), c("other", 100)], 1000, 100)
    expect(closeUp(before, after, false)).toEqual([{ id: "caches", from: 60, cols: 30 }])
  })

  it("S18: a category that only shrank drops the columns it lost, from its end", () => {
    const after = layoutBar([c("apps", 600), c("caches", 100), c("other", 100)], 1000, 100)
    expect(closeUp(before, after, false)).toEqual([{ id: "caches", from: 70, cols: 20 }])
  })

  it("S20: with reduced motion nothing falls; the segment only shrinks", () => {
    const after = layoutBar([c("apps", 600), c("other", 100)], 1000, 100)
    expect(closeUp(before, after, true)).toEqual([])
  })

  it("S18: nothing falls while the bar only grows", () => {
    expect(closeUp([], before, false)).toEqual([])
  })
})

describe("motionPlan", () => {
  it("S20: reduced motion turns off the bar slide, the segment fall and the count-up", () => {
    expect(motionPlan(true)).toEqual({ slide: false, fall: false, countUp: false })
    expect(motionPlan(false)).toEqual({ slide: true, fall: true, countUp: true })
  })
})

describe("fallbackCategories", () => {
  it("S17: with no per-category scan, shows what the overview knows and the rest as Other", () => {
    const junk: Junk[] = [
      { id: "shader_cache", name: "", bytes: 5 * GB, needsAdmin: false, detail: "" },
      { id: "browser_cache", name: "", bytes: 3 * GB, needsAdmin: false, detail: "" },
      { id: "windows_temp", name: "", bytes: 7 * GB, needsAdmin: true, detail: "" },
      { id: "recycle_bin", name: "", bytes: 2 * GB, needsAdmin: false, detail: "" },
    ]
    const out = fallbackCategories(drive(100), junk)
    expect(Object.fromEntries(out.map((o) => [o.id, o.bytes / GB]))).toEqual({ caches: 8, recycleBin: 2, other: 90 })
  })

  it("S17: never reports more than the drive holds", () => {
    const junk: Junk[] = [{ id: "shader_cache", name: "", bytes: 50 * GB, needsAdmin: false, detail: "" }]
    expect(fallbackCategories(drive(10), junk).reduce((a, o) => a + o.bytes, 0)).toBeLessThanOrEqual(10 * GB)
  })
})

describe("the figure", () => {
  it("S18: shows the used space in one unit per drive, one decimal, so a count-up never changes unit", () => {
    expect(figureOf(612.4 * GB, 931 * GB)).toMatchObject({ value: expect.closeTo(612.4, 5), unit: "GB", text: "612.4 GB" })
    expect(figureOf(3 * 1024 ** 4, 4 * 1024 ** 4).text).toBe("3.0 TB")
    expect(figureOf(0, 1000 * GB).text).toBe("0.0 GB")
    expect(totalText(931 * GB)).toBe("of 931 GB used")
  })
})

describe("statusView", () => {
  const cats = inOrder([c("apps", 60 * GB), c("games", 170 * GB)])
  const idle = { drive: drive(588), cats, scanning: false, path: "", scanError: null, clear: { step: "idle" } as const, active: null }

  it("S18: while scanning the line reads Calculating with the folder being read", () => {
    expect(statusView({ ...idle, scanning: true, path: "C:\\Users\\Harry\\AppData" })).toEqual({ kind: "scanning", path: "C:\\Users\\Harry\\AppData" })
  })

  it("S18: while the action runs the line reads Emptying with the item's name and its place in the run", () => {
    const item = { id: "shader_cache", name: "Shader caches", bytes: GB, needsAdmin: false, detail: "" }
    expect(statusView({ ...idle, clear: { step: "emptying", id: "caches", item, index: 1, of: 4 } })).toEqual({ kind: "emptying", name: "Shader caches", index: 1, of: 4 })
  })

  it("S18: a run in progress wins over a hover; a scan wins over a hover; a hover wins over the last result", () => {
    const item = { id: "a", name: "A", bytes: 1, needsAdmin: false, detail: "" }
    expect(statusView({ ...idle, active: "apps", clear: { step: "emptying", id: "caches", item, index: 0, of: 1 } }).kind).toBe("emptying")
    expect(statusView({ ...idle, active: "apps", scanning: true }).kind).toBe("scanning")
    expect(statusView({ ...idle, active: "apps", clear: { step: "done", freed: 5 * GB } }).kind).toBe("hover")
  })

  it("S17: a hovered category shows its size and the finding about it", () => {
    expect(statusView({ ...idle, active: "games" })).toEqual({ kind: "hover", id: "games", bytes: 170 * GB, finding: "Largest, 74% of what is used." })
  })

  it("S18: done says what was freed; a failure says what failed; rest says the free space", () => {
    expect(statusView({ ...idle, clear: { step: "done", freed: 28.6 * GB } })).toEqual({ kind: "done", text: "Freed 28.6 GB." })
    expect(statusView({ ...idle, clear: { step: "failed", message: "Could not clear Shader caches. Access is denied." } }).kind).toBe("failed")
    expect(statusView({ ...idle, scanError: "Access is denied." })).toEqual({ kind: "failed", text: "Could not scan C:. Access is denied." })
    expect(statusView(idle)).toEqual({ kind: "rest", text: "412.0 GB free on C:" })
  })
})
