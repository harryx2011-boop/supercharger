import type { Proc } from "@/lib/live"

type Split = { appsGb: number; cacheGb: number; freeGb: number; totalGb: number }

const MEANING = {
  Apps: "Memory programs are using right now. Supercharger leaves it alone unless an app sits idle.",
  Cache: "Files Windows kept in case you open them again. It hands this back the moment an app needs it.",
  Free: "Empty memory, ready straight away.",
} as const

export type MemoryPart = { name: keyof typeof MEANING; text: string; gb: number; share: number }

/** Apps, Cache and Free in the order the bar draws them, each with what it means and its share of the total. */
export function memoryParts(s: Split): MemoryPart[] {
  const share = (gb: number) => (s.totalGb > 0 ? gb / s.totalGb : 0)
  return [
    { name: "Apps", text: MEANING.Apps, gb: s.appsGb, share: share(s.appsGb) },
    { name: "Cache", text: MEANING.Cache, gb: s.cacheGb, share: share(s.cacheGb) },
    { name: "Free", text: MEANING.Free, gb: s.freeGb, share: share(s.freeGb) },
  ]
}

export type AppRow = { key: string; name: string; bytes: number; share: number }

/** Biggest first; `share` is each app's memory against the biggest one, so the top row fills its bar. */
export function appRows(procs: Proc[]): AppRow[] {
  const sorted = [...procs].sort((a, b) => b.bytes - a.bytes)
  const top = sorted[0]?.bytes ?? 0
  return sorted.map((p, i) => ({ key: `${p.name}:${i}`, name: p.name, bytes: p.bytes, share: top > 0 ? p.bytes / top : 0 }))
}
