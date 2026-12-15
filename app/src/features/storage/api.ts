// Storage calls (Contract "Storage") with browser-only sample data, always marked as sample.
import { call, runJob } from "@/lib/api/call"
import type { DupeGroup, TreeNode } from "./tree"

export type Drive = { mount: string; label: string; fs: string; totalBytes: number; freeBytes: number }
export type Junk = { id: string; name: string; bytes: number; needsAdmin: boolean; detail: string }
export type Overview = { drives: Drive[]; junk: Junk[]; recycleBinBytes: number }
export type CategoryTotal = { id: string; bytes: number }
export type Progress = {
  jobId: string
  kind: string
  files: number
  bytes: number
  path: string
  done?: boolean
  error?: string
  result?: { ok: boolean; savedBytes: number; failed: number }
  partial?: { categories: CategoryTotal[]; tree: TreeNode }
}
export type ScanResult = { tree: TreeNode; bigFiles: { path: string; bytes: number; modified: number | string }[]; categories?: CategoryTotal[] }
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
    { id: "user_temp", name: "Your temp files", bytes: 3.2 * GB, needsAdmin: false, detail: "Your Temp folder. Files changed in the last 24 hours stay." },
    { id: "windows_temp", name: "Windows temp files", bytes: 1.1 * GB, needsAdmin: true, detail: "C:\\Windows\\Temp. Files changed in the last 24 hours stay." },
    { id: "update_cache", name: "Windows Update leftovers", bytes: 4.6 * GB, needsAdmin: true, detail: "Downloaded update files that are already installed." },
    { id: "shader_cache", name: "Shader caches", bytes: 11 * GB, needsAdmin: false, detail: "DirectX, NVIDIA and AMD shader caches. Games rebuild them." },
    { id: "browser_cache", name: "Browser caches", bytes: 9.4 * GB, needsAdmin: false, detail: "Chrome, Edge and Firefox cache folders. Sign-ins and history stay." },
    { id: "thumbnails", name: "Thumbnail cache", bytes: 5 * GB, needsAdmin: false, detail: "Explorer's saved picture and video previews." },
    { id: "crash_dumps", name: "App crash dumps", bytes: 0.4 * GB, needsAdmin: false, detail: "Memory dumps apps left when they crashed." },
    { id: "recycle_bin", name: "Recycle Bin", bytes: 2.3 * GB, needsAdmin: false, detail: "Empties the Recycle Bin on every drive." },
  ],
  recycleBinBytes: 2.3 * GB,
})

const sampleTree = (root: string): TreeNode =>
  n(root, root, 588, [
    n("Users", `${root}\\Users`, 310, [n("Harry", `${root}\\Users\\Harry`, 300, [n("AppData", `${root}\\Users\\Harry\\AppData`, 120), n("Videos", `${root}\\Users\\Harry\\Videos`, 96), n("Downloads", `${root}\\Users\\Harry\\Downloads`, 54), n("Documents", `${root}\\Users\\Harry\\Documents`, 18)])]),
    n("Program Files", `${root}\\Program Files`, 120),
    n("Windows", `${root}\\Windows`, 48),
    n("Program Files (x86)", `${root}\\Program Files (x86)`, 42),
    n("ProgramData", `${root}\\ProgramData`, 30),
    n("pagefile.sys", `${root}\\pagefile.sys`, 24),
  ])

// The sample drive: these twelve add up to the 588 GB used on C:, and the four cache items of the sample junk list add up to Caches.
const SAMPLE_CATEGORIES: CategoryTotal[] = Object.entries({ apps: 58.2, games: 171.6, documents: 22.4, downloads: 37.8, videos: 64.1, photos: 31.5, music: 9.8, developer: 84.3, system: 69.2, caches: 28.6, recycleBin: 2.3, other: 8.2 }).map(([id, gb]) => ({ id, bytes: gb * GB }))
const partial = (i: number) => ({ categories: SAMPLE_CATEGORIES.map((c) => ({ id: c.id, bytes: (c.bytes * (i + 1)) / 12 })), tree: sampleTree("C:") })

const frames = (kind: string) => (jobId: string): Progress[] =>
  Array.from({ length: 12 }, (_, i) => ({ jobId, kind, files: (i + 1) * 21_000, bytes: (i + 1) * 49 * GB, path: `C:\\Users\\Harry\\${["AppData", "Videos", "Downloads"][i % 3]}`, done: i === 11, result: kind === "compress" && i === 11 ? { ok: true, savedBytes: 3.4 * GB, failed: 0 } : undefined, partial: kind === "scan" ? partial(i) : undefined }))

export const storageScan = (root: string, on: (p: Progress) => void, filter = "") =>
  runJob<Progress>("storage_scan", { root, filter: filter.trim() || undefined }, "storage-progress", on, frames("scan"))
export const storageDupes = (root: string, minBytes: number, on: (p: Progress) => void) => runJob<Progress>("storage_dupes", { root, minBytes }, "storage-progress", on, frames("dupes"))
export const storageCompress = (path: string, on: boolean, cb: (p: Progress) => void) => runJob<Progress>("storage_compress", { path, on }, "storage-progress", cb, frames("compress"))

export const scanResult = (jobId: string, root: string) =>
  call<ScanResult>("storage_scan_result", { jobId }, () => ({
    tree: sampleTree(root),
    bigFiles: [
      { path: `${root}\\Users\\Harry\\Videos\\Raw\\gameplay-2026-10-03.mkv`, bytes: 38 * GB, modified: "2026-10-03" },
      { path: `${root}\\Users\\Harry\\.ollama\\models\\blobs\\sha256-6a0746a1`, bytes: 19 * GB, modified: "2026-09-21" },
      { path: `${root}\\Users\\Harry\\Downloads\\win11-24h2.iso`, bytes: 5.8 * GB, modified: "2026-04-11" },
    ],
    categories: SAMPLE_CATEGORIES,
  }))

export const dupesResult = (jobId: string) =>
  call<{ groups: DupeGroup[] }>("storage_dupes_result", { jobId }, () => ({
    groups: [
      { hash: "a1", bytes: 1.2 * GB, keep: "", files: [{ path: "C:\\Users\\Harry\\Downloads\\setup-blender.msi", modified: "2026-03-02" }, { path: "C:\\Users\\Harry\\Desktop\\setup-blender (1).msi", modified: "2026-05-18" }] },
      { hash: "b2", bytes: 0.3 * GB, keep: "", files: [{ path: "D:\\Footage\\clip-04.mp4", modified: "2026-01-09" }, { path: "D:\\Footage\\old\\clip-04.mp4", modified: "2026-02-14" }, { path: "C:\\Users\\Harry\\Videos\\clip-04.mp4", modified: "2026-06-30" }] },
    ],
  }))

export const recycle = (paths: string[]) => call<{ ok: boolean; recycled: number; failed: { path: string; message: string }[] }>("storage_recycle", { paths }, () => ({ ok: true, recycled: paths.length, failed: [] }))
export type CleanReply = { ok: boolean; freedBytes: number; failed: { id: string; message: string }[] }
/** In a browser the sample reply frees what the sample list holds for these ids, so the screen can play the whole run. */
export const clean = (ids: string[]) =>
  call<CleanReply>("storage_clean", { ids }, () => ({ ok: true, freedBytes: sampleOverview().junk.filter((j) => ids.includes(j.id)).reduce((a, j) => a + j.bytes, 0), failed: [] }))

export const sampleFolders = (): KnownFolder[] => [
  { id: "downloads", path: "C:\\Users\\Harry\\Downloads", bytes: 54 * GB },
  { id: "videos", path: "D:\\Moved\\Videos", bytes: 96 * GB, movedFrom: "C:\\Users\\Harry\\Videos" },
  { id: "documents", path: "C:\\Users\\Harry\\Documents", bytes: 18 * GB },
  { id: "pictures", path: "C:\\Users\\Harry\\Pictures", bytes: 7 * GB },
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
