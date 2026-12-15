// Performance dial levels (plan Q60, Q82). Surge is the only purple level.
export type LevelId = "quiet" | "balanced" | "max" | "surge"

const LEVELS: { id: LevelId; from: number; mid: number; name: string; surge: boolean }[] = [
  { id: "surge", from: 90, mid: 95, name: "Surge", surge: true },
  { id: "max", from: 60, mid: 75, name: "Max", surge: false },
  { id: "balanced", from: 25, mid: 50, name: "Balanced", surge: false },
  { id: "quiet", from: 0, mid: 12, name: "Quiet", surge: false },
]

export function levelFor(value: number) {
  const l = LEVELS.find((x) => value >= x.from) ?? LEVELS[LEVELS.length - 1]
  return { id: l.id, name: l.name, surge: l.surge }
}

/** Where the dial sits for an applied level; Balanced's middle when nothing is applied. */
export const dialFor = (id: LevelId | null) => LEVELS.find((l) => l.id === id)?.mid ?? 50

/** Unix seconds, milliseconds or an ISO string, as the backend may send any. */
export function toDate(t: number | string): Date {
  return typeof t === "number" ? new Date(t < 1e12 ? t * 1000 : t) : new Date(t)
}

export const clock = (t: number | string) => toDate(t).toLocaleTimeString("en-US", { hour: "numeric", minute: "2-digit" })

/** The pill under the dial: what is really applied, and when. */
export function levelLabel(id: LevelId | null, appliedAt: number | string | null) {
  const l = LEVELS.find((x) => x.id === id)
  if (!l) return "Not applied yet"
  return appliedAt === null ? `${l.name} applied` : `${l.name} applied ${clock(appliedAt)}`
}
