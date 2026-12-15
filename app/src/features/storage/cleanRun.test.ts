import { describe, expect, it } from "vitest"
import type { CleanReply, Junk } from "./api"
import { runClean } from "./cleanRun"
import type { Res } from "@/lib/api/call"

const GB = 1024 ** 3
const item = (id: string, gb: number): Junk => ({ id, name: `Name ${id}`, bytes: gb * GB, needsAdmin: false, detail: "" })
const live = (freedGB: number, failed: CleanReply["failed"] = []): Res<CleanReply> => ({ kind: "live", data: { ok: !failed.length, freedBytes: freedGB * GB, failed } })

function harness(replies: Res<CleanReply>[]) {
  const log: string[] = []
  const asked: string[][] = []
  const run = async (ids: string[]) => (asked.push(ids), replies.shift()!)
  const ev = {
    step: (j: Junk, i: number, n: number) => log.push(`step ${j.id} ${i + 1}/${n}`),
    freed: (j: Junk, b: number) => log.push(`freed ${j.id} ${b / GB}`),
  }
  return { log, asked, run, ev }
}

describe("runClean", () => {
  it("S18: clears one item at a time, naming each before it runs and reporting what it freed", async () => {
    const h = harness([live(3), live(11)])
    const out = await runClean([item("user_temp", 3), item("shader_cache", 11)], h.run, h.ev)
    expect(h.asked).toEqual([["user_temp"], ["shader_cache"]])
    expect(h.log).toEqual(["step user_temp 1/2", "freed user_temp 3", "step shader_cache 2/2", "freed shader_cache 11"])
    expect(out).toEqual({ freedBytes: 14 * GB })
  })

  it("S18: stops at the first item that fails and says which one and why; earlier items stay freed", async () => {
    const h = harness([live(3), live(0, [{ id: "shader_cache", message: "Access is denied." }]), live(5)])
    const out = await runClean([item("user_temp", 3), item("shader_cache", 11), item("thumbnails", 5)], h.run, h.ev)
    expect(h.asked).toEqual([["user_temp"], ["shader_cache"]])
    expect(out.freedBytes).toBe(3 * GB)
    expect(out.failure).toEqual({ item: expect.objectContaining({ id: "shader_cache" }), message: "Access is denied." })
  })

  it("S18: a call that errors or is not built ends the run with its reason", async () => {
    const e = harness([{ kind: "error", message: "The service stopped." }])
    expect((await runClean([item("a", 1)], e.run, e.ev)).failure?.message).toBe("The service stopped.")
    const u = harness([{ kind: "unbuilt", name: "storage_clean" }])
    expect((await runClean([item("a", 1)], u.run, u.ev)).failure?.message).toBe("Cleaning is not available yet.")
  })

  it("S18: nothing ticked runs nothing", async () => {
    const h = harness([])
    expect(await runClean([], h.run, h.ev)).toEqual({ freedBytes: 0 })
    expect(h.asked).toEqual([])
  })
})
