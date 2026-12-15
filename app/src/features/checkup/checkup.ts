// Checkup data (plan 2026-11-09-v0.3, goals 6-7): the weekly report, its history, the driver
// check, and the words each shows. Links from the driver lookup are data: only NVIDIA https opens.
import { openUrl } from "@tauri-apps/plugin-opener"
import { call, inBrowser } from "@/lib/api/call"

export type Change = "better" | "worse" | "same" | "new"
export type Fix = { kind: "tab" | "optimize" | "clean" | "tweaks" | "startup"; target?: string }
export type Item = { id: string; title: string; now: string; before?: string; change: Change; detail: string; fix?: Fix }
export type Report = { id: string; t: number; items: Item[] }
export type ReportRow = { id: string; t: number; worse: number }
export type Driver = {
  installed: string
  latest?: string
  latestDate?: string
  notesUrl?: string
  pageUrl: string
  status: "current" | "update" | "skipped" | "unknown"
  message?: string
  checkedT: number
}

const WORD: Record<Change, string> = { better: "Better than last week", worse: "Worse than last week", same: "Same as last week", new: "New this week" }
export const changeWord = (c: Change) => WORD[c]

const TAB = { clean: "storage", tweaks: "tweaks", startup: "taskmgr" } as const
/** The tab a fix opens; null for Optimize, which runs in place. */
export const fixTab = (f: Fix) => (f.kind === "optimize" ? null : f.kind === "tab" ? (f.target ?? "dashboard") : TAB[f.kind])

export const reportFocus = (focus: string | null) => (focus?.startsWith("report:") ? focus.slice(7) : null)

export function driverLine(d: Driver) {
  if (d.status === "current") return `You have the latest driver, ${d.installed}.`
  if (d.status === "update") return `${d.latest} is out. You have ${d.installed}.`
  if (d.status === "skipped") return `You skipped ${d.latest}. You have ${d.installed}.`
  return d.message ?? "Could not check NVIDIA's site."
}

export function nvidiaUrl(u: string | undefined) {
  if (!u) return false
  try {
    const url = new URL(u)
    return url.protocol === "https:" && (url.hostname === "nvidia.com" || url.hostname.endsWith(".nvidia.com"))
  } catch {
    return false
  }
}

export async function openLink(u: string) {
  if (!nvidiaUrl(u)) return
  if (inBrowser()) window.open(u, "_blank", "noopener")
  else await openUrl(u)
}

const now = () => Math.floor(Date.now() / 1000)
const week = 7 * 86400

export const sampleReport = (id = "r8"): Report => ({
  id,
  t: now() - 2 * 3600,
  items: [
    { id: "boot", title: "Boot time", now: "55 s", before: "44 s", change: "worse", detail: "Discord and Steam now start with Windows.", fix: { kind: "tab", target: "diagnose" } },
    { id: "junk", title: "Junk", now: "11.2 GB", before: "6.4 GB", change: "worse", detail: "Windows Update left its downloads behind.", fix: { kind: "clean" } },
    { id: "free", title: "Free space on C:", now: "412 GB", before: "431 GB", change: "worse", detail: "A Steam game grew by 19 GB.", fix: { kind: "tab", target: "storage" } },
    { id: "temps", title: "GPU temperature in games", now: "83 °C", before: "76 °C", change: "worse", detail: "It slowed itself down twice this week.", fix: { kind: "tab", target: "gpu" } },
    { id: "stutters", title: "Stutters", now: "3", before: "5", change: "better", detail: "Fewer hitches in Fortnite than last week.", fix: { kind: "tab", target: "diagnose" } },
    { id: "startup", title: "New startup apps", now: "Realtek Audio Console", change: "new", detail: "It was added by a driver update.", fix: { kind: "startup" } },
    { id: "memory", title: "Memory in use when idle", now: "7.9 GB", before: "8.0 GB", change: "same", detail: "About the same as last week." },
  ],
})

export const sampleReports = (): ReportRow[] => Array.from({ length: 8 }, (_, i) => ({ id: `r${8 - i}`, t: now() - i * week - 2 * 3600, worse: [4, 2, 1, 3, 0, 2, 1, 1][i] }))

export const sampleDriver = (): Driver => ({
  installed: "566.14",
  latest: "566.36",
  latestDate: "2026-11-04",
  notesUrl: "https://us.download.nvidia.com/Windows/566.36/566.36-win11-win10-release-notes.pdf",
  pageUrl: "https://www.nvidia.com/en-us/drivers/",
  status: "update",
  checkedT: now() - 3 * 3600,
})

export const runCheckup = () => call<Report>("checkup_run", {}, () => sampleReport(`r${Date.now()}`))
export const getReport = (id: string) => call<Report>("checkup_get", { id }, () => sampleReport(id))
export const checkDriver = (force: boolean) => call<Driver>("driver_check", { force }, sampleDriver)
export const skipDriver = (version: string) => call<{ ok: boolean }>("driver_skip", { version }, () => ({ ok: true }))
