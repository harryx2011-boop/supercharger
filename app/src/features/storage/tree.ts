// Storage shapes (Contract "Storage") and the pure helpers behind the space map and duplicates.
import { bytes } from "@/lib/format"
import type { Progress } from "./api"

export type TreeNode = { name: string; path: string; bytes: number; children: TreeNode[] }
export type DupeGroup = { hash: string; bytes: number; files: { path: string; modified: number | string }[]; keep: string }
export type Slice = { name: string; bytes: number; pct: number; node: TreeNode | null }

/** The `n` biggest children as whole-number shares of the parent; everything else (smaller
 *  folders and loose files) folds into one "Other" slice, left out when it is empty. */
export function slices(parent: TreeNode, n = 8): Slice[] {
  const total = parent.bytes || 1
  const top = [...parent.children].sort((a, b) => b.bytes - a.bytes).slice(0, n)
  const out: Slice[] = top.map((c) => ({ name: c.name, bytes: c.bytes, pct: Math.round((c.bytes / total) * 100), node: c }))
  const rest = parent.bytes - top.reduce((a, c) => a + c.bytes, 0)
  if (rest > 0) out.push({ name: "Other", bytes: rest, pct: Math.round((rest / total) * 100), node: null })
  return out
}

const time = (m: number | string) => (typeof m === "number" ? m : Date.parse(m))

/** Paths ticked for the Recycle Bin: every copy but the keeper (the scan's pick, else the oldest). */
export function preselect(groups: DupeGroup[]) {
  const picked = new Set<string>()
  for (const g of groups) {
    const keep = g.keep || [...g.files].sort((a, b) => time(a.modified) - time(b.modified))[0]?.path
    g.files.forEach((f) => f.path !== keep && picked.add(f.path))
  }
  return picked
}

export const isLastCopy = (g: DupeGroup, picked: Set<string>, path: string) => !picked.has(path) && g.files.every((f) => f.path === path || picked.has(f.path))

export function compressNote(path: string, p: Progress) {
  if (p.error) return `Could not compress ${path}: ${p.error}.`
  const r = p.result
  if (r && !r.ok) return `Compressed ${path}, but ${r.failed} file${r.failed === 1 ? "" : "s"} could not be compressed.`
  return `Compressed ${path}${r && r.savedBytes > 0 ? `, saved ${bytes(r.savedBytes)}` : ""}.`
}
