// Store app remover data (v0.4, from optimizerDuck's Bloatware page): removable Store apps with a
// Safe / Caution / Leave on tag, removal for this user only, and Undo from the removal record.
import { call, type Res } from "@/lib/api/call"
import { failText } from "@/lib/api/reply"

export type AppTag = "safe" | "caution" | "leave_on"
export type StoreApp = { name: string; fullName: string; family: string; display: string; publisher: string; version: string; location: string; tag: AppTag | null; why: string | null }
export type Removed = { fullName: string; family: string; display: string; location: string; at: number }
export type AppsReply = { ok: boolean; done: string[]; failed: { id: string; message: string }[] }

export const APP_TAG: Record<AppTag, string> = { safe: "Safe", caution: "Caution", leave_on: "Leave on" }
export const UNDO_MS = 8000

export function filterApps(list: StoreApp[], q: string, tag: AppTag | null) {
  const s = q.trim().toLowerCase()
  return list.filter((a) => (!tag || a.tag === tag) && (!s || a.display.toLowerCase().includes(s) || a.name.toLowerCase().includes(s) || a.publisher.toLowerCase().includes(s)))
}

export const safeIds = (list: StoreApp[]) => list.filter((a) => a.tag === "safe").map((a) => a.fullName)

/** What a removal does, shown before it runs. */
export function removeAsk(picked: StoreApp[]) {
  const n = picked.length
  const keep = picked.filter((a) => a.tag === "leave_on")
  const warn = keep.length ? ` Supercharger's list says to keep ${keep.map((a) => a.display).join(", ")}.` : ""
  const one = n === 1 ? picked[0].display : `${n} apps`
  return {
    title: `Remove ${one}?`,
    body: `${n === 1 ? "It goes" : "They go"} away for your account only.${warn} Undo puts ${n === 1 ? "it" : "them"} back while Windows still has the files; otherwise the Microsoft Store reinstalls ${n === 1 ? "it" : "them"}.`,
    confirm: n === 1 ? "Remove it" : `Remove ${n} apps`,
    destructive: keep.length > 0,
  }
}

export function said(r: Res<AppsReply>, verb: "Removed" | "Put back") {
  if (r.kind === "unbuilt") return "Removing Store apps is not available yet."
  if (r.kind === "error") return failText(r.message, "Windows refused the change.")
  const done = r.data.done.length
  const head = done ? `${verb} ${done} app${done === 1 ? "" : "s"}.` : ""
  const fail = r.data.failed.map((f) => f.message).filter(Boolean)
  return [head, ...new Set(fail)].filter(Boolean).join(" ") || "Nothing changed."
}

const SAMPLE = (): AppsReply => ({ ok: true, done: [], failed: [] })
export const removeApps = (fullNames: string[]) => call<AppsReply>("apps_remove", { fullNames }, SAMPLE)
export const restoreApps = (fullNames: string[]) => call<AppsReply>("apps_restore", { fullNames }, SAMPLE)

const MS = "Microsoft Corporation"
const row = (name: string, display: string, tag: AppTag | null, why: string | null, publisher = MS): StoreApp => ({
  name,
  fullName: `${name}_1.0.0.0_x64__8wekyb3d8bbwe`,
  family: `${name}_8wekyb3d8bbwe`,
  display,
  publisher,
  version: "1.0.0.0",
  location: `C:\\Program Files\\WindowsApps\\${name}_1.0.0.0_x64__8wekyb3d8bbwe`,
  tag,
  why,
})

export const sampleApps = (): StoreApp[] => [
  row("Microsoft.BingNews", "Microsoft News", "safe", "A news feed. The same news is on the web."),
  row("Microsoft.Getstarted", "Tips", "safe", "Windows tips and tours."),
  row("Clipchamp.Clipchamp", "Clipchamp", "safe", "A video editor. Remove it if you edit video in another app.", "Clipchamp Pty Ltd"),
  row("Microsoft.GamingApp", "Xbox", "caution", "Game Pass PC games install and launch through it."),
  row("SpotifyAB.SpotifyMusic", "Spotify", null, null, "Spotify AB"),
  row("Microsoft.WindowsStore", "Microsoft Store", "leave_on", "Reinstalling any removed app needs it."),
]

export const sampleRemoved = (): Removed[] => []
