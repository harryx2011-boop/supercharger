// Diagnose data (plan 2026-11-09-v0.3, goals 2-5): stutters with their suspects, the slow boot
// explainer, heat and leaks, with browser-only sample data and the words each panel shows.
import { call, type Res } from "@/lib/api/call"
import { failText } from "@/lib/api/reply"
import { bytes } from "@/lib/format"
import { toDate } from "@/features/dashboard/levels"
import { runFix, single, type Culprit, type FixResult } from "@/features/dashboard/culprits"
import type { AppGroup } from "@/features/taskmgr/procs"

export type StutterKind = "frame" | "hang" | "input"
export type StutterRow = { id: string; t: number; kind: StutterKind; app: string; summary: string; topSuspect?: string }
export type Suspect = { name: string; pid: number; score: number; evidence: string[] }
export type Series = { t: number[]; cpu: number[]; dpcPct: number[]; hardFaults: number[]; gpuClockMhz: number[]; gpuTempC: number[]; throttle: number[] }
export type Stutter = { id: string; t: number; kind: StutterKind; app: string; windowS: number; suspects: Suspect[]; series: Series }
export type BootItem = { name: string; kind: string; ms: number; boots: number; fix?: { kind: "startup" | "service"; id: string } }
export type BootExplain = { boots: { t: number; ms: number }[]; trend: "faster" | "slower" | "same" | null; items: BootItem[] }
export type Heat = {
  cpu: { pctOfMax?: number; tempC?: number; slowS: number }
  gpu: { tempC?: number; reasons: string[]; slowS: number }
  cause?: "thermal" | "power" | "fan"
  advice?: string
}
export type Leak = { pid: number; name: string; privateBytes: number; growthBytes: number; sinceT: number; mbPerH: number }
export type Ok = { ok: boolean; message?: string; needsAdmin?: boolean }

export const KIND: Record<StutterKind, string> = { frame: "Frame spike", hang: "Stopped responding", input: "Input lag" }

export const hhmm = (t: number | string) => toDate(t).toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" })
export const whatHappened = (t: number | string) => `What happened at ${hhmm(t)}`
export const stutterFocus = (focus: string | null) => (focus?.startsWith("stutter:") ? focus.slice(8) : null)

export const leakLine = (l: Leak) => `${l.name} has grown ${bytes(l.growthBytes)} since ${hhmm(l.sinceT)}`

export const leakAsCulprit = (l: Leak, exe = ""): Culprit => ({
  app: l.name, pids: [l.pid], exes: [exe], cpu: 0, memBytes: l.privateBytes, diskBps: 0, gpuPct: 0, vramBytes: 0, score: 0,
  reasons: [leakLine(l)], growing: true, fix: { kind: "restart", pid: l.pid, label: "Restart it" },
})

/** A leak names its program but not its path, so the path comes from the live list, matched by
 *  pid and name; `proc_action` then refuses the pid if it runs anything else by the time it acts. */
async function leakExe(l: Leak): Promise<string | null> {
  const r = await call<AppGroup[]>("procs_list", {}, () => [])
  if (r.kind === "sample") return l.name
  if (r.kind !== "live") return null
  const p = r.data.flatMap((g) => g.pids).find((p) => p.pid === l.pid && p.name.toLowerCase() === l.name.toLowerCase())
  return p?.exe || null
}

export const restartLeak = (l: Leak, retry?: number[]): Promise<FixResult> =>
  single(`leak:${l.pid}`, async () => {
    const exe = await leakExe(l)
    return exe ? runFix(leakAsCulprit(l, exe), retry) : { text: `${l.name} is no longer running.` }
  })

const HELD: Record<string, string> = { thermal: "heat", power: "the power limit", other: "another limit" }

/** The GPU's throttle reason ids as one sentence, or null when nothing holds it back. */
export function heatReasons(ids: string[]) {
  const words = [...new Set(ids.map((id) => HELD[id] ?? HELD.other))]
  if (!words.length) return null
  return `Held back by ${words.length > 1 ? `${words.slice(0, -1).join(", ")} and ${words[words.length - 1]}` : words[0]}`
}

const TREND = { faster: "Boots are getting faster.", slower: "Boots are getting slower.", same: "Boots take about as long as before." }
export const bootTrend = (t: BootExplain["trend"]) => (t ? TREND[t] : "Not enough boots yet to see a trend.")

export function bootFixPreview(i: BootItem) {
  const service = i.fix?.kind === "service"
  const what = service ? `Windows starts ${i.name} only when something needs it, instead of at every boot.` : `${i.name} no longer starts when you sign in. You can still open it yourself.`
  const back = service ? "Undo is on the Safety page." : "To turn it back on, use Task Manager › Startup apps."
  return { title: `Turn off ${i.name} at boot?`, body: `${what} It costs about ${(i.ms / 1000).toFixed(1)} s now. ${back}`, confirm: "Turn off", destructive: false }
}

/** What a boot fix's reply says; `asAdmin` when an all-users item needs the Windows prompt. */
export function bootSaid(i: BootItem, r: Res<Ok>, elevated: boolean): { text: string; asAdmin?: true } {
  if (r.kind === "unbuilt") return { text: "Turning this off is not available yet." }
  if (r.kind === "error") return { text: failText(r.message, "Windows refused the change.") }
  if (r.data.ok) return { text: r.data.message ?? `${i.name} no longer starts at boot.` }
  if (r.data.needsAdmin && !elevated) return { text: `${i.name} starts for all users, so Windows will ask for permission.`, asAdmin: true }
  return { text: failText(r.data.message, "Windows refused the change.") }
}

const SAMPLE_OK = (): Ok => ({ ok: true, message: "Sample: nothing changed on your PC." })

export const disableAtBoot = (i: BootItem, elevated = false) =>
  i.fix?.kind === "service"
    ? call<Ok>("service_set", { name: i.fix.id, startType: "manual" }, SAMPLE_OK)
    : call<Ok>("startup_toggle", { id: i.fix?.id, enabled: false, elevated }, SAMPLE_OK)

// ---- sample data (browser preview only) -------------------------------------------------

const now = () => Math.floor(Date.now() / 1000)
const GB = 1024 ** 3

export const sampleStutters = (): StutterRow[] => [
  { id: "s3", t: now() - 1900, kind: "frame", app: "Fortnite", summary: "One frame took 212 ms", topSuspect: "Windows Defender scan" },
  { id: "s2", t: now() - 86400, kind: "hang", app: "Visual Studio Code", summary: "Stopped responding for 4 s", topSuspect: "Disk at 100%" },
  { id: "s1", t: now() - 3 * 86400, kind: "input", app: "Roblox", summary: "Input lagged 90 ms behind", topSuspect: "Discord overlay" },
]

const wave = (n: number, base: number, spike: number, at = 22) => Array.from({ length: n }, (_, i) => Math.max(0, base + Math.sin(i / 3) * base * 0.1 + (Math.abs(i - at) < 3 ? spike * (1 - Math.abs(i - at) / 3) : 0)))

export const sampleStutter = (id: string): Stutter => {
  const row = sampleStutters().find((s) => s.id === id) ?? sampleStutters()[0]
  const n = 30
  return {
    id: row.id, t: row.t, kind: row.kind, app: row.app, windowS: n,
    suspects: [
      { name: "MsMpEng (Windows Defender)", pid: 4120, score: 0.82, evidence: ["CPU jumped from 2% to 41% two seconds before", "Read 380 MB from the disk in the same moment"] },
      { name: "nvlddmkm (GPU driver)", pid: 4, score: 0.44, evidence: ["Interrupt time rose to 6%", "GPU clock dropped from 1905 to 1410 MHz"] },
      { name: "Discord", pid: 1160, score: 0.18, evidence: ["Hard faults rose while it loaded an update"] },
    ],
    series: {
      t: Array.from({ length: n }, (_, i) => row.t - n + i),
      cpu: wave(n, 22, 40), dpcPct: wave(n, 1.2, 5), hardFaults: wave(n, 40, 900), gpuClockMhz: wave(n, 1900, -480), gpuTempC: wave(n, 68, 3), throttle: Array.from({ length: n }, (_, i) => (Math.abs(i - 22) < 2 ? 1 : 0)),
    },
  }
}

export const sampleBoot = (): BootExplain => ({
  boots: [44, 41, 43, 39, 47, 42, 45, 41, 40, 52, 48, 46, 44, 49, 51, 47, 50, 53, 49, 55].map((s, i) => ({ t: now() - (20 - i) * 86400, ms: s * 1000 })),
  trend: "slower",
  items: [
    { name: "Discord", kind: "Startup app", ms: 6200, boots: 18, fix: { kind: "startup", id: "hkcu-run:Discord" } },
    { name: "Steam", kind: "Startup app", ms: 4100, boots: 20, fix: { kind: "startup", id: "hkcu-run:Steam" } },
    { name: "Xbox Live Auth Manager", kind: "Service", ms: 2400, boots: 9, fix: { kind: "service", id: "XblAuthManager" } },
    { name: "Realtek Audio Console", kind: "Startup app", ms: 1800, boots: 14, fix: { kind: "startup", id: "hklm-run:RtkAudio" } },
    { name: "Windows Update", kind: "Windows", ms: 1500, boots: 4 },
  ],
})

export const sampleHeat = (): Heat => ({
  cpu: { pctOfMax: 96, tempC: 78, slowS: 0 },
  gpu: { tempC: 83, reasons: ["thermal", "power"], slowS: 42 },
  cause: "thermal",
  advice: "The GPU slowed itself for 42 s because it reached 83 °C. A steeper fan curve keeps it cooler.",
})

export const sampleLeaks = (): Leak[] => [{ pid: 1160, name: "Discord", privateBytes: 3.9 * GB, growthBytes: 3.2 * GB, sinceT: now() - 7 * 3600, mbPerH: 410 }]
