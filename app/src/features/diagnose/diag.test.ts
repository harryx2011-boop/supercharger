import { beforeEach, describe, expect, it, vi } from "vitest"

const tauri = { calls: [] as [string, Record<string, unknown>][], procs: [] as unknown[] }
vi.mock("@tauri-apps/api/core", () => ({ isTauri: () => true, invoke: async (n: string, a: Record<string, unknown>) => (tauri.calls.push([n, a]), n === "procs_list" ? tauri.procs : { ok: true }) }))
vi.mock("@tauri-apps/api/event", () => ({ listen: async () => () => {} }))

const { bootFixPreview, bootSaid, bootTrend, disableAtBoot, heatReasons, hhmm, leakAsCulprit, leakLine, restartLeak, stutterFocus, whatHappened } = await import("./diag")

const at = (h: number, m: number) => new Date(2026, 10, 8, h, m).getTime() / 1000

describe("diagnose", () => {
  beforeEach(() => void (tauri.calls = []))

  it("U4: Diagnose shows 'What happened at HH:MM' for a stutter", () => {
    expect(whatHappened(at(21, 14))).toBe("What happened at 21:14")
    expect(hhmm(at(9, 5))).toBe("09:05")
    expect(whatHappened(at(21, 14) * 1000)).toBe("What happened at 21:14")
  })

  it("U4: a stutter:<id> focus picks that stutter", () => {
    expect(stutterFocus("stutter:abc")).toBe("abc")
    expect(stutterFocus("boot")).toBeNull()
    expect(stutterFocus(null)).toBeNull()
  })

  it("U4: a leak reads as one sentence and restarts like a culprit", () => {
    const l = { pid: 77, name: "Discord", privateBytes: 3.9 * 1024 ** 3, growthBytes: 3.2 * 1024 ** 3, sinceT: at(14, 0), mbPerH: 410 }
    expect(leakLine(l)).toBe("Discord has grown 3.2 GB since 14:00")
    expect(leakAsCulprit(l)).toMatchObject({ app: "Discord", pids: [77], fix: { kind: "restart", pid: 77 } })
  })

  it("U4: a slow boot item turns off through its own command", async () => {
    await disableAtBoot({ name: "Discord", kind: "startup", ms: 4200, boots: 6, fix: { kind: "startup", id: "hkcu-run:Discord" } })
    await disableAtBoot({ name: "Xbox Live Auth Manager", kind: "service", ms: 2100, boots: 3, fix: { kind: "service", id: "XblAuthManager" } })
    expect(tauri.calls.map(([n, a]) => [n, a.id ?? a.name, a.enabled ?? a.startType])).toEqual([
      ["startup_toggle", "hkcu-run:Discord", false],
      ["service_set", "XblAuthManager", "manual"],
    ])
    expect(bootFixPreview({ name: "Xbox Live Auth Manager", kind: "service", ms: 2100, boots: 3, fix: { kind: "service", id: "x" } }).body).toMatch(/Safety page/)
  })

  it("U4: a startup app turned off says where to turn it back on, since Safety does not list it", () => {
    const body = bootFixPreview({ name: "Discord", kind: "startup", ms: 4200, boots: 6, fix: { kind: "startup", id: "x" } }).body
    expect(body).toMatch(/Task Manager › Startup apps/)
    expect(body).not.toMatch(/Safety/)
  })

  it("U4: an all-users startup item offers to do it as admin, and the retry runs elevated", async () => {
    const i = { name: "Realtek", kind: "startup", ms: 2000, boots: 4, fix: { kind: "startup" as const, id: "hklm-run:RtkAudio" } }
    expect(bootSaid(i, { kind: "live", data: { ok: false, needsAdmin: true } }, false)).toEqual({ text: "Realtek starts for all users, so Windows will ask for permission.", asAdmin: true })
    expect(bootSaid(i, { kind: "live", data: { ok: false, message: "cancelled" } }, true).text).toBe("You said no to the Windows prompt, so nothing changed.")
    expect(bootSaid(i, { kind: "live", data: { ok: true } }, true)).toEqual({ text: "Realtek no longer starts at boot." })
    await disableAtBoot(i, true)
    expect(tauri.calls[tauri.calls.length - 1]).toEqual(["startup_toggle", expect.objectContaining({ id: "hklm-run:RtkAudio", enabled: false, elevated: true })])
  })

  it("U4: a leak restart reads the program's path first, so a reused pid is refused", async () => {
    const l = { pid: 77, name: "Discord.exe", privateBytes: 1, growthBytes: 1, sinceT: 1, mbPerH: 1 }
    tauri.procs = [{ app: "Discord", pids: [{ pid: 77, name: "discord.exe", exe: "C:\D\Discord.exe" }] }]
    await restartLeak(l)
    expect(tauri.calls.filter(([n]) => n === "proc_action").map(([, a]) => [a.pid, a.exe, a.action])).toEqual([[77, "C:\D\Discord.exe", "end"]])
    tauri.calls = []
    tauri.procs = [{ app: "Notepad", pids: [{ pid: 77, name: "notepad.exe", exe: "C:\W\notepad.exe" }] }]
    expect((await restartLeak(l)).text).toBe("Discord.exe is no longer running.")
    expect(tauri.calls.some(([n]) => n === "proc_action")).toBe(false)
  })

  it("U5: heat reasons read in words, not ids", () => {
    expect(heatReasons(["thermal", "power", "other"])).toBe("Held back by heat, the power limit and another limit")
    expect(heatReasons(["thermal"])).toBe("Held back by heat")
    expect(heatReasons([])).toBeNull()
  })

  it("U4: the boot trend reads in words", () => {
    expect(bootTrend("slower")).toMatch(/slower/)
    expect(bootTrend(null)).toMatch(/not enough/i)
  })
})
