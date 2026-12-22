// Storage calls (Contract "Storage") with browser-only sample data, always marked as sample.
import { call, runJob } from "@/lib/api/call"
import type { DupeGroup, TreeNode } from "./tree"

export type Drive = { mount: string; label: string; fs: string; totalBytes: number; freeBytes: number }
export type Junk = { id: string; name: string; bytes: number; needsAdmin: boolean; detail: string }
export type Overview = { drives: Drive[]; junk: Junk[]; recycleBinBytes: number }
export type Progress = { jobId: string; kind: string; files: number; bytes: number; path: string; done?: boolean; error?: string; result?: { ok: boolean; savedBytes: number; failed: number } }
export type ScanResult = { tree: TreeNode; bigFiles: { path: string; bytes: number; modified: number | string }[] }
export type KnownFolder = { id: string; path: string; bytes: number; movedFrom?: string }
export type Ok = { ok: boolean; message?: string }

const GB = 1024 ** 3
const n = (name: string, path: string, gb: number, children: TreeNode[] = []): TreeNode => ({ name, path, bytes: gb * GB, children })

export const sampleOverview = (): Overview => ({
  drives: [
    { mount: "C:", label: "Windows", fs: "NTFS", totalBytes: 1000 * GB, freeBytes: 412 * GB },
    { mount: "D:", label: "Projects", fs: "NTFS", totalBytes: 2000 * GB, freeBytes: 1300 * GB },
  ],
  junk: [
    { id: "user-temp", name: "Your temporary files", bytes: 3.2 * GB, needsAdmin: false, detail: "%TEMP%" },
    { id: "win-temp", name: "Windows temporary files", bytes: 1.1 * GB, needsAdmin: true, detail: "C:\\Windows\\Temp" },
    { id: "update-cache", name: "Windows Update downloads", bytes: 4.6 * GB, needsAdmin: true, detail: "Already installed updates" },
    { id: "shader-cache", name: "GPU shader cache", bytes: 0.8 * GB, needsAdmin: false, detail: "Games rebuild it on next launch" },
    { id: "crash-dumps", name: "Crash dumps", bytes: 0.4 * GB, needsAdmin: false, detail: "Old app crash reports" },
  ],
  recycleBinBytes: 2.3 * GB,
})

const sampleTree = (root: string): TreeNode =>
  n(root, root, 588, [
    n("Users", `${root}\\Users`, 310, [n("user", `${root}\\Users\\user`, 300, [n("AppData", `${root}\\Users\\user\\AppData`, 120), n("Videos", `${root}\\Users\\user\\Videos`, 96), n("Downloads", `${root}\\Users\\user\\Downloads`, 54), n("Documents", `${root}\\Users\\user\\Documents`, 18)])]),
    n("Program Files", `${root}\\Program Files`, 120),
    n("Windows", `${root}\\Windows`, 48),
    n("Program Files (x86)", `${root}\\Program Files (x86)`, 42),
    n("ProgramData", `${root}\\ProgramData`, 30),
    n("pagefile.sys", `${root}\\pagefile.sys`, 24),
  ])

const frames = (kind: string) => (jobId: string): Progress[] =>
  Array.from({ length: 12 }, (_, i) => ({ jobId, kind, files: (i + 1) * 21_000, bytes: (i + 1) * 49 * GB, path: `C:\\Users\\user\\${["AppData", "Videos", "Downloads"][i % 3]}`, done: i === 11, result: kind === "compress" && i === 11 ? { ok: true, savedBytes: 3.4 * GB, failed: 0 } : undefined }))

export const storageScan = (root: string, on: (p: Progress) => void) => runJob<Progress>("storage_scan", { root }, "storage-progress", on, frames("scan"))
export const storageDupes = (root: string, minBytes: number, on: (p: Progress) => void) => runJob<Progress>("storage_dupes", { root, minBytes }, "storage-progress", on, frames("dupes"))
export const storageCompress = (path: string, on: boolean, cb: (p: Progress) => void) => runJob<Progress>("storage_compress", { path, on }, "storage-progress", cb, frames("compress"))

export const scanResult = (jobId: string, root: string) =>
  call<ScanResult>("storage_scan_result", { jobId }, () => ({
    tree: sampleTree(root),
    bigFiles: [
      { path: `${root}\\Users\\user\\Videos\\Raw\\gameplay-2026-10-03.mkv`, bytes: 38 * GB, modified: "2026-10-03" },
      { path: `${root}\\Users\\user\\.ollama\\models\\blobs\\sha256-6a0746a1`, bytes: 19 * GB, modified: "2026-09-21" },
      { path: `${root}\\Users\\user\\Downloads\\win11-24h2.iso`, bytes: 5.8 * GB, modified: "2026-04-11" },
    ],
  }))

export const dupesResult = (jobId: string) =>
  call<{ groups: DupeGroup[] }>("storage_dupes_result", { jobId }, () => ({
    groups: [
      { hash: "a1", bytes: 1.2 * GB, keep: "", files: [{ path: "C:\\Users\\user\\Downloads\\setup-blender.msi", modified: "2026-03-02" }, { path: "C:\\Users\\user\\Desktop\\setup-blender (1).msi", modified: "2026-05-18" }] },
      { hash: "b2", bytes: 0.3 * GB, keep: "", files: [{ path: "D:\\Footage\\clip-04.mp4", modified: "2026-01-09" }, { path: "D:\\Footage\\old\\clip-04.mp4", modified: "2026-02-14" }, { path: "C:\\Users\\user\\Videos\\clip-04.mp4", modified: "2026-06-30" }] },
    ],
  }))

export const recycle = (paths: string[]) => call<{ ok: boolean; recycled: number; failed: { path: string; message: string }[] }>("storage_recycle", { paths }, () => ({ ok: true, recycled: paths.length, failed: [] }))
export const clean = (ids: string[]) => call<{ ok: boolean; freedBytes: number; failed: { id: string; message: string }[] }>("storage_clean", { ids }, () => ({ ok: true, freedBytes: 0, failed: [] }))

export const sampleFolders = (): KnownFolder[] => [
  { id: "downloads", path: "C:\\Users\\user\\Downloads", bytes: 54 * GB },
  { id: "videos", path: "D:\\Moved\\Videos", bytes: 96 * GB, movedFrom: "C:\\Users\\user\\Videos" },
  { id: "documents", path: "C:\\Users\\user\\Documents", bytes: 18 * GB },
  { id: "pictures", path: "C:\\Users\\user\\Pictures", bytes: 7 * GB },
]
const SAMPLE_OK = (): Ok => ({ ok: true, message: "Sample: nothing moved on your PC." })
const FOLDER_NAMES: Record<string, string> = { downloads: "Downloads", videos: "Videos", documents: "Documents", pictures: "Pictures", music: "Music", desktop: "Desktop" }

/** Where a known folder goes on another drive: a new folder the backend accepts (never a drive root). */
export const moveTarget = (drive: string, id: string) => `${drive.replace(/\\+$/, "")}\\Supercharger moves\\${FOLDER_NAMES[id] ?? id}`

export const moveFolder = (id: string, target: string) => call<Ok>("storage_move_folder", { id, target }, SAMPLE_OK)
export const moveBack = (id: string) => call<Ok>("storage_move_back", { id }, SAMPLE_OK)

export const otherDrives = (drives: Drive[], path: string) => drives.filter((d) => d.mount.slice(0, 2).toUpperCase() !== path.slice(0, 2).toUpperCase())
export const RECYCLE_BIN = "recycle_bin"
export const defaultJunk = (junk: Junk[]) => new Set(junk.filter((j) => !j.needsAdmin && j.id !== RECYCLE_BIN).map((j) => j.id))
