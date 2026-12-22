// Scheduled tasks data (plan 2026-11-16-v0.4, Track B): every Windows scheduled task with its
// owner, state and run times, and the changes the elevated task-set tool makes.
import { call, hasData, type Res } from "@/lib/api/call"
import { failText } from "@/lib/api/reply"
import type { Ask } from "@/components/confirm-dialog"

export type Task = {
  path: string
  name: string
  folder: string
  microsoft: boolean
  /** The state word Windows printed, in the PC's language. */
  state: string
  enabled: boolean
  lastRun: string | null
  lastResult: number | null
  nextRun: string | null
  author: string | null
}
export type Scope = "all" | "microsoft" | "third_party"
export type TaskOp = "run" | "end" | "enable" | "disable" | "delete"
export type Reply = { ok: boolean; message?: string; backup?: string; path?: string }
export type Undo = { path: string; backup: string }
export type Note = { text: string; undo?: Undo }
export type TaskAction = { op: TaskOp; label: string; disabled?: boolean; destructive?: boolean }

export const SCOPES: { id: Scope; label: string }[] = [
  { id: "all", label: "All" },
  { id: "microsoft", label: "Microsoft" },
  { id: "third_party", label: "Third-party" },
]

/** How long the Undo toast stays after a delete. */
export const UNDO_MS = 8000

export function filterTasks(list: Task[], q: string, scope: Scope) {
  const s = q.trim().toLowerCase()
  return list.filter((t) => (scope === "all" || t.microsoft === (scope === "microsoft")) && (!s || t.name.toLowerCase().includes(s) || t.path.toLowerCase().includes(s)))
}

/** Windows' own last-result number: 0 is success, anything else reads as the usual hex code. */
export const fmtResult = (n: number | null) => (n === null ? "—" : n === 0 ? "OK" : `0x${(n >>> 0).toString(16)}`)

export function taskActions(t: Task): TaskAction[] {
  return [
    { op: "run", label: "Run now", disabled: !t.enabled },
    { op: "end", label: "End" },
    t.enabled ? { op: "disable", label: "Disable" } : { op: "enable", label: "Enable" },
    { op: "delete", label: "Delete", destructive: true },
  ]
}

export function deleteAsk(t: Task): Ask {
  const whose = t.microsoft ? `This is a Microsoft task, so Windows or an app may expect it. ` : ""
  return {
    title: `Delete ${t.name}?`,
    body: `${whose}${t.path} is removed from the Windows Task Scheduler. Its definition is saved first, and Undo puts it back for ${UNDO_MS / 1000} seconds. Windows asks for permission.`,
    confirm: "Delete it",
    cancel: "Keep it",
    destructive: true,
  }
}

const DONE: Record<TaskOp | "restore", string> = { run: "Started", end: "Stopped", enable: "Enabled", disable: "Disabled", delete: "Deleted", restore: "Restored" }

/** What the status line says after a change; a delete that saved a backup also carries its Undo. */
export function outcome(r: Res<Reply>, name: string, op: TaskOp | "restore", path: string): Note {
  if (r.kind === "unbuilt") return { text: "Changing scheduled tasks is not available yet." }
  if (r.kind === "error") return { text: failText(r.message, "Windows refused the change.") }
  if (!r.data.ok) return { text: failText(r.data.message, "Windows refused the change.") }
  const text = r.data.message ?? `${DONE[op]} ${name}.`
  return op === "delete" && hasData(r) && r.data.backup ? { text, undo: { path, backup: r.data.backup } } : { text }
}

const SAMPLE = (): Reply => ({ ok: true, message: "Sample: nothing changed on your PC.", backup: "sample-0-0.xml" })
export const runTask = (op: TaskOp | "restore", path: string, backup?: string) => call<Reply>("task_set", { op, path, backup }, SAMPLE)

export const sampleTasks = (): Task[] => [
  { path: "\\Microsoft\\Windows\\Defrag\\ScheduledDefrag", name: "ScheduledDefrag", folder: "\\Microsoft\\Windows\\Defrag", microsoft: true, state: "Ready", enabled: true, lastRun: "11/16/2026 3:00:00 AM", lastResult: 0, nextRun: "11/23/2026 3:00:00 AM", author: "Microsoft Corporation" },
  { path: "\\Microsoft\\Windows\\Application Experience\\Microsoft Compatibility Appraiser", name: "Microsoft Compatibility Appraiser", folder: "\\Microsoft\\Windows\\Application Experience", microsoft: true, state: "Ready", enabled: true, lastRun: "11/15/2026 9:12:00 PM", lastResult: 0, nextRun: "11/17/2026 9:12:00 PM", author: "Microsoft Corporation" },
  { path: "\\Microsoft\\Windows\\Customer Experience Improvement Program\\Consolidator", name: "Consolidator", folder: "\\Microsoft\\Windows\\Customer Experience Improvement Program", microsoft: true, state: "Disabled", enabled: false, lastRun: null, lastResult: 267011, nextRun: null, author: "Microsoft Corporation" },
  { path: "\\MicrosoftEdgeUpdateTaskMachineCore", name: "MicrosoftEdgeUpdateTaskMachineCore", folder: "\\", microsoft: false, state: "Ready", enabled: true, lastRun: "11/16/2026 6:07:51 PM", lastResult: 0, nextRun: "11/16/2026 9:07:51 PM", author: "Microsoft Corporation" },
  { path: "\\MicrosoftEdgeUpdateTaskMachineUA", name: "MicrosoftEdgeUpdateTaskMachineUA", folder: "\\", microsoft: false, state: "Ready", enabled: true, lastRun: "11/16/2026 6:07:51 PM", lastResult: 0, nextRun: "11/16/2026 7:07:51 PM", author: "Microsoft Corporation" },
  { path: "\\AetherDashboard", name: "AetherDashboard", folder: "\\", microsoft: false, state: "Ready", enabled: true, lastRun: "11/16/2026 4:27:21 PM", lastResult: 0, nextRun: null, author: null },
  { path: "\\Vendor\\Sync Tool", name: "Sync Tool", folder: "\\Vendor", microsoft: false, state: "Disabled", enabled: false, lastRun: "11/1/2026 1:00:00 PM", lastResult: -2147023840, nextRun: null, author: "DESKTOP-PC\\user" },
]
