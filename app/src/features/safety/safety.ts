// Safety page data (plan 2026-11-09-v0.3, goal 9): every change Supercharger made, newest first,
// from all its logs, each with Undo, plus the restore points it created and Start with Windows.
import { call, type Res } from "@/lib/api/call"
import { failText } from "@/lib/api/reply"

export type Source = "tweaks" | "cuda" | "move" | "gpu" | "level" | "service" | "profile" | "autostart" | "agent_config" | "restore_point"
export type Entry = { id: string; t: number; source: Source; title: string; detail: string; undo?: { needsAdmin: boolean }; undone: boolean }
export type Ok = { ok: boolean; message?: string; needsAdmin?: boolean }

export const SOURCE: Record<Source, string> = {
  tweaks: "Tweak",
  cuda: "CUDA setting",
  move: "Folder move",
  gpu: "GPU setting",
  level: "Performance level",
  service: "Windows service",
  profile: "Profile switch",
  autostart: "Start with Windows",
  agent_config: "Agent setup",
  restore_point: "Restore point",
}

export function splitSafety(list: Entry[]) {
  const sorted = [...list].sort((a, b) => b.t - a.t)
  return { changes: sorted.filter((e) => e.source !== "restore_point"), points: sorted.filter((e) => e.source === "restore_point") }
}

export const canUndo = (e: Entry) => !!e.undo && !e.undone

export const undoAsk = (e: Entry) => ({
  title: `Undo ${e.title}?`,
  body: `${e.detail} goes back to how it was before Supercharger changed it.${e.undo?.needsAdmin ? " Windows will ask for permission." : ""}`,
  confirm: "Undo",
})

/** An undo's reply in words. `ok` comes first: some undos always report `needsAdmin`. */
export function undoSaid(e: Entry, r: Res<Ok>) {
  if (r.kind === "unbuilt") return "Undo is not available yet."
  if (r.kind === "error") return failText(r.message, "Windows refused the undo.")
  if (r.data.ok) return r.data.message ?? `${e.title} is undone.`
  if (r.data.needsAdmin && !r.data.message) return "Windows needs admin rights to undo this."
  return failText(r.data.message, "Windows refused the undo.")
}

const SAMPLE_OK = (): Ok => ({ ok: true, message: "Sample: nothing changed on your PC." })
export const undoEntry = (id: string) => call<Ok>("safety_undo", { id }, SAMPLE_OK)
export const setAutostart = (on: boolean) => call<{ ok: boolean }>("autostart_set", { on }, () => ({ ok: true }))

const now = () => Math.floor(Date.now() / 1000)
const h = 3600

export const sampleSafety = (): Entry[] => [
  { id: "p1", t: now() - 0.4 * h, source: "profile", title: "Gaming profile", detail: "Max level for Fortnite", undo: { needsAdmin: false }, undone: false },
  { id: "s1", t: now() - 3 * h, source: "service", title: "4 services set to Manual", detail: "Xbox services, Fax, Retail Demo", undo: { needsAdmin: true }, undone: false },
  { id: "m1", t: now() - 26 * h, source: "move", title: "Ollama models moved to D:", detail: "The Ollama models folder", undo: { needsAdmin: false }, undone: false },
  { id: "t1", t: now() - 50 * h, source: "tweaks", title: "3 tweaks", detail: "Game Mode, telemetry and advertising ID", undo: { needsAdmin: true }, undone: false },
  { id: "rp1", t: now() - 50 * h, source: "restore_point", title: "Before Supercharger tweaks", detail: "Windows restore point", undone: false },
  { id: "g1", t: now() - 74 * h, source: "gpu", title: "GPU power limit 190 W", detail: "The GPU power limit", undo: { needsAdmin: true }, undone: true },
  { id: "a1", t: now() - 300 * h, source: "autostart", title: "Start with Windows on", detail: "Supercharger opens in the tray when you sign in", undo: { needsAdmin: false }, undone: false },
]
