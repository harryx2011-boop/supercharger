// Services manager data (plan 2026-11-09-v0.3, goal 13; Q20): every Windows service with its
// state, startup type and a Safe / Caution / Leave on tag, single changes and the bloat batch.
import { call } from "@/lib/api/call"

export type StartType = "auto" | "delayed" | "manual" | "disabled"
export type Tag = "safe" | "caution" | "leave_on"
export type Service = { name: string; display: string; state: "running" | "stopped" | "other"; startType: StartType; tag?: Tag; why?: string; source?: string; critical: boolean }
export type Bloat = { name: string; display: string; startType: StartType; recommended: StartType; tag: Tag; why: string; source: string }
export type Change = { startType?: StartType; state?: "running" | "stopped" }
export type Reply = { ok: boolean; message?: string; batchId?: string; needsAdmin?: boolean }

export const TAG: Record<Tag, string> = { safe: "Safe", caution: "Caution", leave_on: "Leave on" }
export const START: Record<StartType, string> = { auto: "Automatic", delayed: "Automatic, delayed", manual: "Manual", disabled: "Disabled" }

export function filterServices(list: Service[], q: string, tag: Tag | null) {
  const s = q.trim().toLowerCase()
  return list.filter((x) => (!tag || x.tag === tag) && (!s || x.display.toLowerCase().includes(s) || x.name.toLowerCase().includes(s)))
}

/** What one change does, shown before it runs. */
export function serviceAsk(s: Service, c: Change) {
  const what = c.state
    ? c.state === "stopped" ? `${s.display} stops now and starts again at the next boot if its startup type says so.` : `${s.display} starts now.`
    : `${s.display} changes from ${START[s.startType]} to ${START[c.startType!]}.`
  const warn = s.tag === "leave_on" ? " Supercharger's list says to leave this one on." : s.tag === "caution" ? " Some apps or devices may need it." : ""
  return {
    title: c.state ? `${c.state === "stopped" ? "Stop" : "Start"} ${s.display}?` : `Set ${s.display} to ${START[c.startType!]}?`,
    body: `${what}${warn} Windows asks for permission, and Undo is on the Safety page.`,
    confirm: c.state ? (c.state === "stopped" ? "Stop it" : "Start it") : "Change it",
    destructive: s.tag === "leave_on",
  }
}

export const defaultBloat = (list: Bloat[]) => new Set(list.filter((b) => b.tag === "safe" && b.startType !== b.recommended).map((b) => b.name))
export const bloatChanges = (list: Bloat[], picked: Set<string>) => list.filter((b) => picked.has(b.name) && b.startType !== b.recommended).map((b) => ({ name: b.name, startType: b.recommended }))

const SAMPLE = (): Reply => ({ ok: true, message: "Sample: nothing changed on your PC." })
export const setService = (name: string, c: Change) => call<Reply>("service_set", { name, ...c }, SAMPLE)
export const applyBloat = (changes: { name: string; startType: StartType }[]) => call<Reply>("services_apply", { changes }, SAMPLE)
export const undoServices = (batchId: string) => call<Reply>("service_undo", { batchId }, SAMPLE)

const XBOX = "Only Xbox apps and Game Pass sign-in use it."
const SRC = "https://learn.microsoft.com/windows/application-management/per-user-services-in-windows"

export const sampleServices = (): Service[] => [
  { name: "XblAuthManager", display: "Xbox Live Auth Manager", state: "stopped", startType: "manual", tag: "safe", why: XBOX, source: SRC, critical: false },
  { name: "XboxGipSvc", display: "Xbox Accessory Management", state: "running", startType: "auto", tag: "caution", why: "Xbox controllers over USB use it for updates.", source: SRC, critical: false },
  { name: "Fax", display: "Fax", state: "stopped", startType: "manual", tag: "safe", why: "Sends and receives faxes.", source: SRC, critical: false },
  { name: "RetailDemo", display: "Retail Demo Service", state: "stopped", startType: "manual", tag: "safe", why: "Runs the shop display mode.", source: SRC, critical: false },
  { name: "DiagTrack", display: "Connected User Experiences and Telemetry", state: "running", startType: "auto", tag: "caution", why: "Sends diagnostic data to Microsoft.", source: SRC, critical: false },
  { name: "SysMain", display: "SysMain", state: "running", startType: "auto", tag: "caution", why: "Preloads apps you use often; little gain on an SSD.", source: SRC, critical: false },
  { name: "Spooler", display: "Print Spooler", state: "running", startType: "auto", tag: "leave_on", why: "Printing and Print to PDF need it.", source: SRC, critical: false },
  { name: "WSearch", display: "Windows Search", state: "running", startType: "delayed", tag: "leave_on", why: "Start menu and File Explorer search need it.", source: SRC, critical: false },
  { name: "Audiosrv", display: "Windows Audio", state: "running", startType: "auto", tag: "leave_on", why: "All sound goes through it.", source: SRC, critical: true },
  { name: "RpcSs", display: "Remote Procedure Call (RPC)", state: "running", startType: "auto", critical: true },
  { name: "NVDisplay.ContainerLocalSystem", display: "NVIDIA Display Container LS", state: "running", startType: "auto", critical: false },
]

export const sampleBloat = (): Bloat[] => [
  { name: "XboxGipSvc", display: "Xbox Accessory Management", startType: "auto", recommended: "manual", tag: "caution", why: "Xbox controllers over USB use it for updates.", source: SRC },
  { name: "DiagTrack", display: "Connected User Experiences and Telemetry", startType: "auto", recommended: "disabled", tag: "safe", why: "Sends diagnostic data to Microsoft.", source: SRC },
  { name: "MapsBroker", display: "Downloaded Maps Manager", startType: "auto", recommended: "manual", tag: "safe", why: "Only the Maps app uses it.", source: SRC },
  { name: "Fax", display: "Fax", startType: "manual", recommended: "disabled", tag: "safe", why: "Sends and receives faxes.", source: SRC },
  { name: "RetailDemo", display: "Retail Demo Service", startType: "manual", recommended: "disabled", tag: "safe", why: "Runs the shop display mode.", source: SRC },
]
