import { beforeEach, describe, expect, it, vi } from "vitest"

const tauri = { on: true, calls: [] as [string, Record<string, unknown>][], reply: (): unknown => ({ ok: true }) }
vi.mock("@tauri-apps/api/core", () => ({
  isTauri: () => tauri.on,
  invoke: async (n: string, a: Record<string, unknown>) => (tauri.calls.push([n, a]), tauri.reply()),
}))
vi.mock("@tauri-apps/api/event", () => ({ listen: async () => () => {} }))

const { fixPreview, runFix, sampleCulprits } = await import("./culprits")
const { navNow } = await import("@/lib/nav")
type C = ReturnType<typeof sampleCulprits>[number]

const culprit = (kind: C["fix"]["kind"], pids = [41, 42]): C => ({
  app: "Chrome", pids, exes: pids.map((p) => `C:\Chrome\chrome-${p}.exe`), cpu: 31, memBytes: 9.1 * 1024 ** 3, diskBps: 0, gpuPct: 2, vramBytes: 0, score: 80,
  reasons: ["9.1 GB RAM, growing"], growing: true, fix: { kind, pid: pids[0], label: "Fix" },
})
const sent = () => tauri.calls.map(([n, a]) => [n, { pid: a.pid, action: a.action, priority: a.priority, elevated: a.elevated }])

describe("culprit fixes", () => {
  beforeEach(() => {
    tauri.calls = []
    tauri.on = true
    tauri.reply = () => ({ ok: true })
  })

  it("U2: end, trim and lower priority call proc_action on each of the app's processes", async () => {
    await runFix(culprit("end"))
    await runFix(culprit("trim"))
    await runFix(culprit("priority", [7]))
    expect(sent()).toEqual([
      ["proc_action", { pid: 41, action: "end", priority: undefined, elevated: false }],
      ["proc_action", { pid: 42, action: "end", priority: undefined, elevated: false }],
      ["proc_action", { pid: 41, action: "trim", priority: undefined, elevated: false }],
      ["proc_action", { pid: 42, action: "trim", priority: undefined, elevated: false }],
      ["proc_action", { pid: 7, action: "priority", priority: "below_normal", elevated: false }],
    ])
  })

  it("U2: restart ends the app so its memory comes back", async () => {
    const o = await runFix(culprit("restart", [9]))
    expect(sent()).toEqual([["proc_action", { pid: 9, action: "end", priority: undefined, elevated: false }]])
    expect(o.text).toMatch(/open it again/i)
  })

  it("U2: open Task Manager changes nothing and opens the tab on that app", async () => {
    await runFix(culprit("taskmgr"))
    expect(tauri.calls).toEqual([])
    expect(navNow()).toMatchObject({ tab: "taskmgr", focus: "app:Chrome" })
  })

  it("U2: a process that runs as admin asks first, then retries elevated", async () => {
    tauri.reply = () => ({ ok: false, needsAdmin: true })
    const o = await runFix(culprit("trim", [5]))
    expect(o.retry).toEqual([5])
    tauri.reply = () => ({ ok: true })
    tauri.calls = []
    await runFix(culprit("trim", [5]), o.retry)
    expect(sent()).toEqual([["proc_action", { pid: 5, action: "trim", priority: undefined, elevated: true }]])
  })

  it("U2: in a plain browser a fix changes nothing and says so", async () => {
    tauri.on = false
    expect((await runFix(culprit("end"))).text).toMatch(/sample/i)
  })

  it("U2: every fix that changes something says what it will do first", () => {
    for (const k of ["end", "trim", "priority", "restart"] as const) {
      const p = fixPreview(culprit(k))
      expect(p?.title).toContain("Chrome")
      expect(p?.body.length).toBeGreaterThan(20)
    }
    expect(fixPreview(culprit("taskmgr"))).toBeNull()
  })

  it("U2: every pid goes with the program it ran, so a pid Windows reused is refused", async () => {
    await runFix(culprit("end"))
    expect(tauri.calls.map(([, a]) => [a.pid, a.exe])).toEqual([[41, "C:\Chrome\chrome-41.exe"], [42, "C:\Chrome\chrome-42.exe"]])
  })

  it("U2: a pid with no program path is not acted on, since nothing could check it", async () => {
    const c = { ...culprit("end"), exes: ["C:\Chrome\chrome.exe", ""] }
    const o = await runFix(c)
    expect(tauri.calls.map(([, a]) => a.pid)).toEqual([41])
    expect(o.text).toMatch(/1 of its processes could not be changed/)
  })

  it("U2: the admin retry sends each pid's own program too", async () => {
    await runFix(culprit("trim"), [42])
    expect(tauri.calls.map(([, a]) => [a.pid, a.exe, a.elevated])).toEqual([[42, "C:\Chrome\chrome-42.exe", true]])
  })

  it("U2: a double click runs a fix once", async () => {
    let release = () => {}
    tauri.reply = () => new Promise((r) => (release = () => r({ ok: true })))
    const first = runFix(culprit("end", [9]))
    const second = await runFix(culprit("end", [9]))
    expect(second.text).toBe("")
    release()
    await first
    expect(tauri.calls.length).toBe(1)
  })
})
