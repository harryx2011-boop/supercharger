// The one list of tabs (spec S1). A new tab is a feature folder plus one line here.
import type { ComponentType } from "react"
import {
  CalendarCheck,
  ChartBar,
  Cpu,
  Gauge,
  GraphicsCard,
  HardDrives,
  Memory,
  Pulse,
  ShieldCheck,
  SlidersHorizontal,
  Sparkle,
  Stethoscope,
  ToggleRight,
  type Icon,
} from "@phosphor-icons/react"
import type { useLive } from "@/lib/use-live"
import { AiScreen } from "@/features/ai/AiScreen"
import { AnalyticsScreen } from "@/features/analytics/AnalyticsScreen"
import { CheckupScreen } from "@/features/checkup/CheckupScreen"
import { CudaScreen } from "@/features/cuda/CudaScreen"
import { CustomizeScreen } from "@/features/customize/CustomizeScreen"
import { DashboardScreen } from "@/features/dashboard/DashboardScreen"
import { DiagnoseScreen } from "@/features/diagnose/DiagnoseScreen"
import { GpuScreen } from "@/features/gpu/GpuScreen"
import { MemoryScreen } from "@/features/memory/MemoryScreen"
import { SafetyScreen } from "@/features/safety/SafetyScreen"
import { TaskManagerScreen } from "@/features/taskmgr/TaskManagerScreen"
import { StorageScreen } from "@/features/storage/StorageScreen"
import { TweaksScreen } from "@/features/tweaks/TweaksScreen"

export type Tab = {
  value: string
  label: string
  icon: Icon
  screen: ComponentType<{ live: ReturnType<typeof useLive> }>
  /** Shown on the phone tab bar (under 760 px); every other tab sits under More. */
  bar?: true
}

export const TABS: Tab[] = [
  { value: "dashboard", label: "Dashboard", icon: Gauge, screen: DashboardScreen, bar: true },
  { value: "analytics", label: "Analytics", icon: ChartBar, screen: AnalyticsScreen },
  { value: "memory", label: "Memory", icon: Memory, screen: MemoryScreen, bar: true },
  { value: "taskmgr", label: "Task Manager", icon: Pulse, screen: TaskManagerScreen },
  { value: "gpu", label: "GPU", icon: GraphicsCard, screen: GpuScreen, bar: true },
  { value: "cuda", label: "CUDA", icon: Cpu, screen: CudaScreen },
  { value: "tweaks", label: "Tweaks", icon: SlidersHorizontal, screen: TweaksScreen, bar: true },
  { value: "customize", label: "Customize", icon: ToggleRight, screen: CustomizeScreen },
  { value: "storage", label: "Storage", icon: HardDrives, screen: StorageScreen },
  { value: "diagnose", label: "Diagnose", icon: Stethoscope, screen: DiagnoseScreen },
  { value: "checkup", label: "Checkup", icon: CalendarCheck, screen: CheckupScreen },
  { value: "safety", label: "Safety", icon: ShieldCheck, screen: SafetyScreen },
  { value: "ai", label: "AI", icon: Sparkle, screen: AiScreen },
]

export const DEFAULT_TAB = "dashboard"

export function splitBar(tabs: Tab[], active: string) {
  const bar = tabs.filter((t) => t.bar)
  const more = tabs.filter((t) => !t.bar)
  return { bar, more, moreActive: more.some((t) => t.value === active) }
}
