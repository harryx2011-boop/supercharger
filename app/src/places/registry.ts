import type { ComponentType } from "react"
import {
  Gauge,
  GraphicsCard,
  HardDrives,
  Memory,
  Pulse,
  Robot,
  ShieldCheck,
  SlidersHorizontal,
  Stethoscope,
  type Icon,
} from "@phosphor-icons/react"
import type { useLive } from "@/lib/use-live"

export type Live = ReturnType<typeof useLive>
export type PlaceProps = { live: Live; section?: string }
export type PlaceModule = { default: ComponentType<PlaceProps> }

export type Place = {
  id: string
  label: string
  icon: Icon
  /** Rail group 1, 2 or 3; a hairline separates the groups. */
  group: 1 | 2 | 3
  /** The one muted sentence under the title; leave it out when the title says enough. */
  blurb?: string
  load: () => Promise<PlaceModule>
}

export const PLACES: Place[] = [
  { id: "dashboard", label: "Dashboard", icon: Gauge, group: 1, blurb: "What is using your PC right now, and what to fix first.", load: () => import("./dashboard/Place") },
  { id: "optimize", label: "Optimize", icon: SlidersHorizontal, group: 1, load: () => import("./optimize/Place") },
  { id: "memory", label: "Memory", icon: Memory, group: 1, blurb: "How your memory is used and which apps hold the most.", load: () => import("./memory/Place") },
  { id: "storage", label: "Storage", icon: HardDrives, group: 1, load: () => import("./storage/Place") },
  { id: "apps", label: "Apps", icon: Pulse, group: 2, blurb: "Running apps, startup, services, scheduled tasks and Store apps.", load: () => import("./apps/Place") },
  { id: "gpu", label: "GPU", icon: GraphicsCard, group: 2, blurb: "Power, clocks, fan and sensors for your graphics card, and the tools for CUDA and AI.", load: () => import("./gpu/Place") },
  { id: "diagnose", label: "Diagnose", icon: Stethoscope, group: 2, blurb: "Find the cause of stutters, slow boots, heat and memory leaks.", load: () => import("./diagnose/Place") },
  { id: "safety", label: "Safety", icon: ShieldCheck, group: 3, blurb: "Every change Supercharger made, with a way to undo it.", load: () => import("./safety/Place") },
  { id: "ai", label: "AI", icon: Robot, group: 3, blurb: "Let an AI assistant watch and tune your PC, within the levels you set.", load: () => import("./ai/Place") },
]

export const DEFAULT_PLACE = "dashboard"

/** The 13 tab ids of the old app, for `goTo`, `?tab=` and the Rust `nav` event; `section` names the part of the place. */
export const LEGACY_TABS: Record<string, { place: string; section?: string; label: string }> = {
  dashboard: { place: "dashboard", label: "Dashboard" },
  analytics: { place: "dashboard", section: "analytics", label: "Analytics" },
  memory: { place: "memory", label: "Memory" },
  taskmgr: { place: "apps", label: "Task Manager" },
  gpu: { place: "gpu", label: "GPU" },
  cuda: { place: "gpu", section: "cuda", label: "CUDA" },
  tweaks: { place: "optimize", label: "Tweaks" },
  customize: { place: "optimize", section: "customize", label: "Customize" },
  storage: { place: "storage", label: "Storage" },
  diagnose: { place: "diagnose", label: "Diagnose" },
  checkup: { place: "diagnose", section: "checkup", label: "Checkup" },
  safety: { place: "safety", label: "Safety" },
  ai: { place: "ai", label: "AI" },
}

/** Every id `goTo` accepts: the nine places and the old tab ids. */
export const NAV_IDS = [...new Set([...PLACES.map((p) => p.id), ...Object.keys(LEGACY_TABS)])]

/** Turns any accepted id into its place and, for an old id, the section to show; an unknown id opens Dashboard. */
export function resolvePlace(id: string): { place: Place; section?: string } {
  const direct = PLACES.find((p) => p.id === id)
  if (direct) return { place: direct }
  const old = LEGACY_TABS[id]
  const place = PLACES.find((p) => p.id === old?.place) ?? PLACES[0]
  return { place, section: old?.section }
}
