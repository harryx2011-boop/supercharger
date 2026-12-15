// The culprit list (plan 2026-11-09-v0.3, goal 1): what is working the PC hardest, worst first,
// each with its reason in words and one fix. End, trim and priority reuse `proc_action`.
import { call } from "@/lib/api/call"
import { goTo } from "@/lib/nav"
import { actOnEach, type ActionReply } from "@/features/taskmgr/procs"

export type FixKind = "end" | "trim" | "priority" | "restart" | "taskmgr"
export type Culprit = {
  app: string
  pids: number[]
  /** Each pid's program path ("" when unreadable), sent with the fix so a reused pid is refused. */
  exes: string[]
  cpu: number
  memBytes: number
  diskBps: number
  gpuPct: number
  vramBytes: number
  score: number
  reasons: string[]
  growing: boolean
  fix: { kind: FixKind; pid: number; label: string }
}

const GB = 1024 ** 3
let tick = 0
const paths = (app: string, n: number) => Array<string>(n).fill(`C:\\Program Files\\${app}\\${app}.exe`)

export function sampleCulprits(): Culprit[] {
  const w = 1 + Math.sin(++tick / 2) * 0.15
  return [
    { app: "Ollama", pids: [1000, 1001], exes: paths("Ollama", 2), cpu: 38 * w, memBytes: 9.1 * GB, diskBps: 0, gpuPct: 71, vramBytes: 6.2 * GB, score: 92, reasons: ["6.2 GB of 8 GB VRAM", "71% GPU"], growing: false, fix: { kind: "end", pid: 1000, label: "End it" } },
    { app: "Discord", pids: [1160, 1161], exes: paths("Discord", 2), cpu: 2, memBytes: 3.9 * GB, diskBps: 0, gpuPct: 1, vramBytes: 0.2 * GB, score: 64, reasons: ["Has grown 3.2 GB since 14:00"], growing: true, fix: { kind: "restart", pid: 1160, label: "Restart it" } },
    { app: "Firefox", pids: [1080, 1081, 1082, 1083], exes: paths("Firefox", 4), cpu: 4 * w, memBytes: 2.8 * GB, diskBps: 0, gpuPct: 2, vramBytes: 0.3 * GB, score: 41, reasons: ["2.8 GB RAM, growing"], growing: true, fix: { kind: "trim", pid: 1080, label: "Trim memory" } },
    { app: "Roblox", pids: [1040], exes: paths("Roblox", 1), cpu: 14 * w, memBytes: 2.1 * GB, diskBps: 1.2e6, gpuPct: 22, vramBytes: 1.1 * GB, score: 37, reasons: ["14% CPU in the background"], growing: false, fix: { kind: "priority", pid: 1040, label: "Lower priority" } },
    { app: "Windows Search", pids: [880], exes: paths("Windows Search", 1), cpu: 3, memBytes: 0.2 * GB, diskBps: 18e6, gpuPct: 0, vramBytes: 0, score: 22, reasons: ["Reading the disk at 18 MB/s"], growing: false, fix: { kind: "taskmgr", pid: 880, label: "Show in Task Manager" } },
  ]
}

const ACTION = {
  end: { action: "end" },
  restart: { action: "end" },
  trim: { action: "trim" },
  priority: { action: "priority", priority: "below_normal" },
} as const

const DONE: Record<Exclude<FixKind, "taskmgr">, (app: string) => string> = {
  end: (a) => `Ended ${a}.`,
  restart: (a) => `Ended ${a}, so its memory is back. Open it again when you need it.`,
  trim: (a) => `Trimmed ${a}'s memory.`,
  priority: (a) => `${a} now waits for your other apps until it restarts.`,
}

/** What a fix will change, shown before it runs; null when it only opens a tab. */
export function fixPreview(c: Culprit): { title: string; body: string; confirm: string; destructive: boolean } | null {
  const n = c.pids.length
  const many = n === 2 ? "both of its processes" : n > 2 ? `all ${n} of its processes` : "it"
  switch (c.fix.kind) {
    case "end":
      return { title: `End ${c.app}?`, body: `Windows closes ${many} now. Anything not saved in it is lost.`, confirm: "End it", destructive: true }
    case "restart":
      return { title: `Restart ${c.app}?`, body: `Supercharger closes ${many} so the memory it built up comes back. Open it again and it starts fresh. Anything not saved in it is lost.`, confirm: "Close it", destructive: true }
    case "trim":
      return { title: `Trim ${c.app}'s memory?`, body: `Windows moves the memory ${c.app} is not using right now out of RAM. Nothing closes, and it reads back anything it needs.`, confirm: "Trim", destructive: false }
    case "priority":
      return { title: `Lower ${c.app}'s priority?`, body: `${c.app} gets CPU time after your other apps until it restarts. Nothing closes.`, confirm: "Lower it", destructive: false }
    case "taskmgr":
      return null
  }
}

export type FixResult = { text: string; retry?: number[] }

const running = new Set<string>()

/** Runs `f` unless a run for `key` is still going, so a double click acts once. */
export async function single(key: string, f: () => Promise<FixResult>): Promise<FixResult> {
  if (running.has(key)) return { text: "" }
  running.add(key)
  try {
    return await f()
  } finally {
    running.delete(key)
  }
}

/** Runs a culprit's fix. `retry` holds the processes to run again as admin after Windows asked. */
export const runFix = (c: Culprit, retry?: number[]) => single(c.app, () => fix(c, retry))

async function fix(c: Culprit, retry?: number[]): Promise<FixResult> {
  if (c.fix.kind === "taskmgr") {
    goTo("taskmgr", `app:${c.app}`)
    return { text: "" }
  }
  const kind = c.fix.kind
  const elevated = !!retry
  const exe = (pid: number) => c.exes[c.pids.indexOf(pid)] ?? ""
  const all = retry ?? c.pids
  const pids = all.filter((pid) => exe(pid))
  const o = await actOnEach(pids, elevated, (pid) =>
    call<ActionReply>("proc_action", { pid, exe: exe(pid), ...ACTION[kind], elevated }, () => ({ ok: true, message: "Sample: nothing changed on your PC." })),
  )
  const failed = o.failed.length + all.length - pids.length
  if (o.stop) return { text: o.stop }
  if (o.needsAdmin.length) return { text: `${c.app} runs as admin, so Windows will ask for permission.`, retry: o.needsAdmin }
  if (!o.done) return { text: o.failed[0] ?? `Supercharger could not check which program ${c.app} is, so nothing changed.` }
  return { text: DONE[kind](c.app) + (failed ? ` ${failed} of its processes could not be changed.` : "") }
}
