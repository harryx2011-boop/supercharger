// Auto profiles (plan 2026-11-09-v0.3, goal 12): what each profile sets, which apps start it,
// the one that is on now, and what Save will change. The service switches them on its own.
import { call } from "@/lib/api/call"
import { hhmm } from "@/features/diagnose/diag"
import type { LevelId } from "./levels"

/** The switch behind `pauseCleaner`: it only stops the one Optimize run a Surge profile starts. */
export const SKIP_OPTIMIZE_LABEL = "Skips the Optimize run when it turns on"

export type Profile = { id: string; name: string; level: LevelId; pauseCleaner: boolean; recorder: "normal" | "sensitive"; games: boolean; triggers: string[] }
export type Profiles = {
  enabled: boolean
  profiles: Profile[]
  active: { id: string; app: string; sinceT: number | string; previous?: LevelId } | null
  service: boolean
}
export type Ok = { ok: boolean; message?: string }

export const LEVEL_NAME: Record<LevelId, string> = { quiet: "Quiet", balanced: "Balanced", max: "Max", surge: "Surge" }

export const sampleProfiles = (): Profiles => ({
  enabled: true,
  service: true,
  profiles: [
    { id: "gaming", name: "Gaming", level: "max", pauseCleaner: true, recorder: "sensitive", games: true, triggers: [] },
    { id: "ai", name: "AI", level: "max", pauseCleaner: true, recorder: "normal", games: false, triggers: ["python.exe", "ollama.exe", "ComfyUI.exe", "LM Studio.exe", "claude.exe", "codex.exe", "gemini.exe"] },
    { id: "everyday", name: "Everyday", level: "balanced", pauseCleaner: false, recorder: "normal", games: false, triggers: [] },
  ],
  active: { id: "gaming", app: "Fortnite", sinceT: Date.now() / 1000 - 1500, previous: "balanced" },
})

/** Program names typed one per line or comma-separated, without blanks or repeats. */
export function parseTriggers(text: string) {
  const seen = new Set<string>()
  return text
    .split(/[,\n]/)
    .map((s) => s.trim())
    .filter((s) => s && !seen.has(s.toLowerCase()) && seen.add(s.toLowerCase()))
}

/** Each change Save makes, in words, shown above the Save button. */
export function profileChanges(before: Profiles, after: Profiles) {
  const out: string[] = []
  if (before.enabled !== after.enabled) out.push(after.enabled ? "Profiles switch on their own again" : "Profiles stop switching on their own")
  for (const p of after.profiles) {
    const b = before.profiles.find((x) => x.id === p.id)
    if (!b) continue
    if (b.level !== p.level) out.push(`${p.name} sets ${LEVEL_NAME[p.level]} instead of ${LEVEL_NAME[b.level]}`)
    if (b.pauseCleaner !== p.pauseCleaner) out.push(`${p.name} ${p.pauseCleaner ? "skips" : "no longer skips"} the Optimize run when it turns on`)
    if (b.recorder !== p.recorder) out.push(`${p.name} records stutters ${p.recorder === "sensitive" ? "more eagerly" : "as usual"}`)
    if (b.games !== p.games) out.push(`${p.name} ${p.games ? "turns on" : "no longer turns on"} for games`)
    if (b.triggers.join("\n") !== p.triggers.join("\n")) out.push(`${p.name} turns on for ${p.triggers.length ? p.triggers.join(", ") : "no apps by name"}`)
  }
  return out
}

/** "Gaming is on for Fortnite since 21:02", or null when no profile is on. */
export function activeLine(p: Profiles) {
  if (!p.active) return null
  const name = p.profiles.find((x) => x.id === p.active!.id)?.name ?? p.active.id
  return `${name} is on for ${p.active.app} since ${hhmm(p.active.sinceT)}`
}

/** The undo button: the dial level the automatic switch replaced, when the service knows it. */
export function backLabel(p: Profiles) {
  const prev = p.active?.previous
  return prev ? `Back to ${LEVEL_NAME[prev]}` : "Undo the switch"
}

const SAMPLE_OK = (): Ok => ({ ok: true, message: "Sample: nothing changed on your PC." })
export const saveProfiles = (p: Profiles) => call<Ok>("profiles_set", { enabled: p.enabled, profiles: p.profiles }, SAMPLE_OK)
export const undoProfile = () => call<Ok>("profile_undo", {}, SAMPLE_OK)
