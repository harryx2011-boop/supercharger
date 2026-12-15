// Per-area AI levels (AI plan Q43): Watch reads, Clean runs safe cleanups, Tune makes safe tweaks
// and asks first. Expert always needs the Windows permission prompt. Mirrors the backend's rule.

export const LEVELS = ["watch", "clean", "tune"] as const
export type Level = (typeof LEVELS)[number]
export type AreaLevel = { area: string; level: Level }

export const AREAS: { id: string; label: string; detail: string }[] = [
  { id: "memory", label: "Memory", detail: "Free RAM and clear the standby list." },
  { id: "storage", label: "Storage", detail: "Clean junk and send files to the Recycle Bin." },
  { id: "cpu", label: "CPU", detail: "Lower busy apps, end processes, startup apps." },
  { id: "gpu", label: "GPU", detail: "Read what uses the graphics card." },
  { id: "tweaks", label: "Tweaks", detail: "Apply Windows tweaks." },
  { id: "services", label: "Services", detail: "Windows services." },
  { id: "diagnose", label: "Diagnose", detail: "Read stutters, boot time, heat and leaks." },
  { id: "queue", label: "Queue", detail: "Heavy work waiting its turn." },
]

export const LEVEL_LABEL: Record<Level, string> = { watch: "Watch", clean: "Clean", tune: "Tune" }

export const allows = (area: Level, tool: Level) => LEVELS.indexOf(tool) <= LEVELS.indexOf(area)

const areaLabel = (id: string) => AREAS.find((a) => a.id === id)?.label ?? id

export const raiseMessage = (area: string, level: Level) => `Raise ${areaLabel(area)} to ${LEVEL_LABEL[level]} to allow this`

/** Every area in display order; one the service did not list reads as Watch. */
export function ordered(levels: AreaLevel[]): AreaLevel[] {
  return AREAS.map((a) => ({ area: a.id, level: levels.find((l) => l.area === a.id)?.level ?? "watch" }))
}
