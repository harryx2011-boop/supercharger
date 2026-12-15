// Task Manager data (plan Q76-Q81, Contract "Task Manager"): `procs_list` groups processes by
// app; the helpers sort, filter and total them for the table. Sample data only in a browser.
import { call, type Res } from "@/lib/api/call"

export type Priority = "idle" | "below_normal" | "normal" | "above_normal" | "high" | "realtime"
export type Proc = {
  pid: number
  name: string
  exe: string
  cpu: number
  memBytes: number
  gpuPct: number | null
  vramBytes: number | null
  diskReadBps: number | null
  diskWriteBps: number | null
  netRxBps: number | null
  netTxBps: number | null
  priority: Priority
  affinityMask: number
  elevated: boolean
}
export type AppGroup = {
  app: string
  pids: Proc[]
  cpu: number
  memBytes: number
  gpuPct: number | null
  vramBytes: number | null
  diskBps: number | null
  netRxBps: number | null
  netTxBps: number | null
}
export type SortKey = "app" | "cpu" | "memBytes" | "gpuPct" | "vramBytes" | "diskBps" | "netRxBps"
export type ProcAction = "end" | "trim" | "priority" | "affinity" | "open_location"
export type ActionReply = { ok: boolean; message?: string; needsAdmin?: boolean }
export type Startup = { id: string; name: string; command: string; publisher?: string; location: string; enabled: boolean; needsAdmin: boolean }
export type Boot = { t: number; ms: number }

export function sortGroups(list: AppGroup[], key: SortKey, dir: "asc" | "desc") {
  const sign = dir === "asc" ? 1 : -1
  return [...list].sort((a, b) => {
    const d = key === "app" ? a.app.localeCompare(b.app) : (a[key] ?? -1) - (b[key] ?? -1)
    return d ? d * sign : a.app.localeCompare(b.app)
  })
}

export function filterGroups(list: AppGroup[], q: string) {
  const s = q.trim().toLowerCase()
  if (!s) return list
  return list.filter((g) => g.app.toLowerCase().includes(s) || g.pids.some((p) => p.name.toLowerCase().includes(s)))
}

export function totals(list: AppGroup[]) {
  return list.reduce((t, g) => ({ cpu: t.cpu + g.cpu, memBytes: t.memBytes + g.memBytes, procs: t.procs + g.pids.length }), { cpu: 0, memBytes: 0, procs: 0 })
}

export const coresFromMask = (mask: number, n: number) => Array.from({ length: n }, (_, i) => Math.floor(mask / 2 ** i) % 2 === 1)
export const maskFromCores = (cores: boolean[]) => cores.reduce((m, on, i) => (on ? m + 2 ** i : m), 0)

// ---- calls -------------------------------------------------------------------------------

const GB = 1024 ** 3
let tick = 0
const APPS: [string, string[], number, number, number][] = [
  ["Ollama", ["ollama", "ollama_llama_server"], 9, 4.2, 38],
  ["Roblox", ["RobloxPlayerBeta"], 14, 2.1, 22],
  ["Firefox", ["firefox", "firefox", "firefox", "firefox"], 4, 1.4, 2],
  ["Visual Studio Code", ["Code", "Code", "Code"], 3, 1.6, 1],
  ["Discord", ["Discord", "Discord"], 1.5, 1.1, 1],
  ["Steam", ["steam", "steamwebhelper"], 0.6, 0.9, 0],
  ["Windows Explorer", ["explorer"], 0.4, 0.7, 0],
  ["Spotify", ["Spotify", "Spotify"], 1, 0.6, 0],
  ["OBS Studio", ["obs64"], 2, 0.5, 6],
]

/** Sample only: nine apps that wobble each read so the preview looks alive. */
export function sampleProcs(): AppGroup[] {
  tick++
  return APPS.map(([app, names, cpu, gb, gpu], gi) => {
    const pids: Proc[] = names.map((name, i) => {
      const w = 1 + Math.sin(tick / 2 + gi + i) * 0.3
      return {
        pid: 1000 + gi * 40 + i, name, exe: `C:\\Program Files\\${app}\\${name}.exe`, cpu: (cpu / names.length) * w,
        memBytes: ((gb * GB) / names.length) * (1 + Math.sin(tick / 5 + i) * 0.03), gpuPct: gpu / names.length, vramBytes: gpu ? (gpu / 10) * GB : 0,
        diskReadBps: gi % 3 === 0 ? 2e5 * w : 0, diskWriteBps: gi % 4 === 0 ? 8e4 * w : 0, netRxBps: gi % 2 ? 3e4 * w : 0, netTxBps: gi % 2 ? 6e3 * w : 0,
        priority: "normal", affinityMask: 0xffff, elevated: false,
      }
    })
    const sum = (f: (p: Proc) => number | null) => pids.reduce((a, p) => a + (f(p) ?? 0), 0)
    return {
      app, pids, cpu: sum((p) => p.cpu), memBytes: sum((p) => p.memBytes), gpuPct: sum((p) => p.gpuPct), vramBytes: sum((p) => p.vramBytes),
      diskBps: sum((p) => (p.diskReadBps ?? 0) + (p.diskWriteBps ?? 0)), netRxBps: sum((p) => p.netRxBps), netTxBps: sum((p) => p.netTxBps),
    }
  })
}

export function sampleStartup(): Startup[] {
  return [
    { id: "hkcu-run:Discord", name: "Discord", command: "Update.exe --processStart Discord.exe", publisher: "Discord Inc.", location: "Your startup list", enabled: true, needsAdmin: false },
    { id: "hkcu-run:Steam", name: "Steam", command: "steam.exe -silent", publisher: "Valve", location: "Your startup list", enabled: true, needsAdmin: false },
    { id: "hklm-run:RtkAudio", name: "Realtek Audio Console", command: "RtkAudUService64.exe", publisher: "Realtek", location: "All users", enabled: true, needsAdmin: true },
    { id: "folder:Spotify", name: "Spotify", command: "Spotify.exe --autostart", publisher: "Spotify AB", location: "Startup folder", enabled: false, needsAdmin: false },
  ]
}

export const sampleBoots = (): Boot[] => [41, 38, 44, 36, 35].map((s, i) => ({ t: Date.now() / 1000 - (5 - i) * 86400, ms: s * 1000 }))

export const procAction = (p: { pid: number; exe: string; action: ProcAction; priority?: Priority; affinity?: number; elevated?: boolean }) =>
  call<ActionReply>("proc_action", p, () => ({ ok: true, message: "Sample: nothing changed on your PC." }))

export const startupToggle = (p: { id: string; enabled: boolean; elevated?: boolean }) =>
  call<ActionReply>("startup_toggle", p, () => ({ ok: true, message: "Sample: nothing changed on your PC." }))

export function stillRunning(snap: Proc[], now: AppGroup[]) {
  const live = new Map(now.flatMap((g) => g.pids).map((p) => [p.pid, p]))
  return snap.filter((p) => {
    const n = live.get(p.pid)
    return !!n && n.exe === p.exe && n.name === p.name
  })
}

export type Outcome<P = Proc> = { done: number; needsAdmin: P[]; failed: string[]; stop?: string }

export async function actOnEach<P>(pids: P[], elevated: boolean, send: (p: P) => Promise<Res<ActionReply>>): Promise<Outcome<P>> {
  const out: Outcome<P> = { done: 0, needsAdmin: [], failed: [] }
  for (const p of pids) {
    const r = await send(p)
    if (r.kind === "unbuilt") return { ...out, stop: "Process actions are not available yet." }
    if (r.kind === "sample") return { ...out, stop: r.data.message ?? "Sample: nothing changed." }
    if (r.kind === "error") out.failed.push(r.message)
    else if (r.data.needsAdmin && !elevated) out.needsAdmin.push(p)
    else if (!r.data.ok) out.failed.push(r.data.message ?? "Windows refused the change")
    else out.done++
  }
  return out
}
