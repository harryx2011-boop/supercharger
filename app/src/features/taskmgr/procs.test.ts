import { describe, expect, it } from "vitest"
import type { Res } from "@/lib/api/call"
import { actOnEach, coresFromMask, filterGroups, maskFromCores, sortGroups, stillRunning, totals, type ActionReply, type AppGroup, type Proc } from "./procs"

const g = (app: string, cpu: number, memBytes: number, pids: string[] = [app]): AppGroup => ({
  app,
  cpu,
  memBytes,
  gpuPct: 0,
  vramBytes: 0,
  diskBps: 0,
  netRxBps: 0,
  netTxBps: 0,
  pids: pids.map((name, i) => ({
    pid: i + 1, name, exe: `C:\\${name}.exe`, cpu, memBytes, gpuPct: 0, vramBytes: 0,
    diskReadBps: 0, diskWriteBps: 0, netRxBps: 0, netTxBps: 0, priority: "normal", affinityMask: 3, elevated: false,
  })),
})

describe("task manager helpers", () => {
  const list = [g("Code", 3, 900), g("Chrome", 12, 2000, ["chrome", "chrome"]), g("Ollama", 9, 4000)]

  it("S1: sorts groups by a column either way, ties by name", () => {
    expect(sortGroups(list, "cpu", "desc").map((x) => x.app)).toEqual(["Chrome", "Ollama", "Code"])
    expect(sortGroups(list, "memBytes", "asc").map((x) => x.app)).toEqual(["Code", "Chrome", "Ollama"])
    expect(sortGroups(list, "app", "asc").map((x) => x.app)).toEqual(["Chrome", "Code", "Ollama"])
    expect(sortGroups([g("b", 1, 1), g("a", 1, 1)], "cpu", "desc").map((x) => x.app)).toEqual(["a", "b"])
  })

  it("S2: filters by app or process name, case blind", () => {
    expect(filterGroups(list, "CHROME").map((x) => x.app)).toEqual(["Chrome"])
    expect(filterGroups(list, "").length).toBe(3)
  })

  it("S3: totals the visible groups", () => {
    expect(totals(list)).toMatchObject({ cpu: 24, memBytes: 6900, procs: 4 })
  })

  it("S4: turns a core mask into ticks and back", () => {
    expect(coresFromMask(5, 4)).toEqual([true, false, true, false])
    expect(maskFromCores([true, false, true, false])).toBe(5)
    expect(maskFromCores([false, false])).toBe(0)
  })
})

describe("review fixes", () => {
  const proc = (pid: number, name: string): Proc => ({
    pid, name, exe: `C:\${name}.exe`, cpu: 0, memBytes: 0, gpuPct: 0, vramBytes: 0,
    diskReadBps: 0, diskWriteBps: 0, netRxBps: 0, netTxBps: 0, priority: "normal", affinityMask: 3, elevated: false,
  })
  const group = (pids: Proc[]): AppGroup => ({ ...g("x", 0, 0), pids })

  it("B2: keeps only the pids that still run the same program", () => {
    const snap = [proc(10, "chrome"), proc(11, "chrome"), proc(12, "chrome")]
    const now = [group([proc(10, "chrome"), { ...proc(11, "chrome"), exe: "C:\Windows\notepad.exe" }]), group([proc(12, "svchost")])]
    expect(stillRunning(snap, now).map((p) => p.pid)).toEqual([10])
    expect(stillRunning(snap, [])).toEqual([])
  })

  it("I3: goes on past a failed pid and hands back only the ones that need admin", async () => {
    const replies: Record<number, Res<ActionReply>> = {
      1: { kind: "live", data: { ok: false, message: "that process has ended" } },
      2: { kind: "live", data: { ok: false, needsAdmin: true } },
      3: { kind: "live", data: { ok: true } },
    }
    const sent: number[] = []
    const out = await actOnEach([proc(1, "a"), proc(2, "b"), proc(3, "c")], false, async (p) => (sent.push(p.pid), replies[p.pid]))
    expect(sent).toEqual([1, 2, 3])
    expect(out).toMatchObject({ done: 1, failed: ["that process has ended"] })
    expect(out.needsAdmin.map((p) => p.pid)).toEqual([2])
  })
})
