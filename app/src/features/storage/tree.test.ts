import { describe, expect, it } from "vitest"
import { compressNote, isLastCopy, preselect, slices, type DupeGroup, type TreeNode } from "./tree"
import { defaultJunk, moveTarget, otherDrives } from "./api"

const node = (name: string, bytes: number, children: TreeNode[] = []): TreeNode => ({ name, path: `C:\\${name}`, bytes, children })

describe("storage helpers", () => {
  it("S1: lays out the biggest children as shares of the parent, folding the rest into Other", () => {
    const root = node("C:", 100, [node("a", 10), node("b", 50), node("c", 25), node("d", 5)])
    const out = slices(root, 2)
    expect(out.map((s) => [s.name, s.pct])).toEqual([["b", 50], ["c", 25], ["Other", 25]])
    expect(out[2].node).toBeNull()
    // Files sitting directly in the folder count toward Other too (children sum 90 of 100).
    expect(slices(node("x", 10, [node("y", 10)]), 3).map((s) => s.name)).toEqual(["y"])
  })

  it("S2: pre-selects every copy except the one to keep (the oldest when the scan names none)", () => {
    const groups: DupeGroup[] = [
      { hash: "h1", bytes: 5, keep: "B", files: [{ path: "A", modified: 3 }, { path: "B", modified: 9 }] },
      { hash: "h2", bytes: 5, keep: "", files: [{ path: "C", modified: 7 }, { path: "D", modified: 2 }, { path: "E", modified: 4 }] },
    ]
    expect([...preselect(groups)].sort()).toEqual(["A", "C", "E"])
  })
})

describe("folder move target", () => {
  it("moves a known folder into a new folder on the drive, never the drive root", () => {
    expect(moveTarget("D:", "downloads")).toBe("D:\\Supercharger moves\\Downloads")
    expect(moveTarget("E:\\", "videos")).toBe("E:\\Supercharger moves\\Videos")
    expect(moveTarget("D:", "custom")).toBe("D:\\Supercharger moves\\custom")
  })
})

describe("review fixes", () => {
  const drive = (mount: string) => ({ mount, label: "", fs: "NTFS", totalBytes: 10, freeBytes: 10 })

  it("I4: offers only other drives as move targets, whatever form the mount takes", () => {
    expect(otherDrives([drive("C:\\"), drive("D:\\")], "C:\\Users\\user\\Documents").map((d) => d.mount)).toEqual(["D:\\"])
    expect(otherDrives([drive("c:"), drive("E:")], "C:\\Users\\user\\Videos").map((d) => d.mount)).toEqual(["E:"])
  })

  it("I6: reads the compress result from the last event, and says when it failed", () => {
    const p = { jobId: "j", kind: "compress", files: 3, bytes: 9, path: "", done: true }
    expect(compressNote("C:\Users", { ...p, result: { ok: true, savedBytes: 2 * 1024 ** 3, failed: 0 } })).toBe("Compressed C:\Users, saved 2.0 GB.")
    expect(compressNote("C:\Users", { ...p, result: { ok: false, savedBytes: 0, failed: 4 } })).toBe("Compressed C:\Users, but 4 files could not be compressed.")
    expect(compressNote("C:\Users", { ...p, error: "access denied" })).toBe("Could not compress C:\Users: access denied.")
  })

  it("I5: the last copy left in a group cannot be ticked", () => {
    const g: DupeGroup = { hash: "h", bytes: 5, keep: "", files: [{ path: "A", modified: 1 }, { path: "B", modified: 2 }, { path: "C", modified: 3 }] }
    expect(isLastCopy(g, new Set(["B", "C"]), "A")).toBe(true)
    expect(isLastCopy(g, new Set(["C"]), "A")).toBe(false)
    expect(isLastCopy(g, new Set(["B", "C"]), "B")).toBe(false)
  })

  it("B1: Junk Clean never pre-ticks the Recycle Bin or admin items", () => {
    const j = (id: string, needsAdmin = false) => ({ id, name: id, bytes: 1, needsAdmin, detail: "" })
    expect([...defaultJunk([j("user_temp"), j("windows_temp", true), j("recycle_bin"), j("browser_cache")])]).toEqual(["user_temp", "browser_cache"])
  })
})
