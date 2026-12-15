import { beforeEach, describe, expect, it, vi } from "vitest"

const tauri = { on: false, reply: (() => Promise.resolve(null)) as (name: string, args: unknown) => Promise<unknown> }
vi.mock("@tauri-apps/api/core", () => ({ isTauri: () => tauri.on, invoke: (n: string, a: unknown) => tauri.reply(n, a) }))
vi.mock("@tauri-apps/api/event", () => ({ listen: async () => () => {} }))

const { call, isUnbuilt } = await import("./call")

describe("call", () => {
  beforeEach(() => {
    tauri.on = false
  })

  it("answers with marked sample data in a plain browser", async () => {
    expect(await call("tweaks_list", {}, () => [1])).toEqual({ kind: "sample", data: [1] })
  })

  it("says unbuilt when the backend stub answers 'not built yet'", async () => {
    tauri.on = true
    tauri.reply = () => Promise.reject("procs_list: not built yet")
    expect(await call("procs_list")).toEqual({ kind: "unbuilt", name: "procs_list" })
  })

  it("passes params flat and as args, so stubs and typed bodies both read them", async () => {
    tauri.on = true
    let seen: unknown
    tauri.reply = (_n, a) => ((seen = a), Promise.resolve({ ok: true }))
    expect(await call("level_apply", { level: "max" })).toEqual({ kind: "live", data: { ok: true } })
    expect(seen).toEqual({ level: "max", args: { level: "max" } })
  })

  it("keeps any other error as its message", async () => {
    tauri.on = true
    tauri.reply = () => Promise.reject("Access is denied")
    expect(await call("health")).toEqual({ kind: "error", message: "Access is denied" })
    expect(isUnbuilt("x: Not built yet")).toBe(true)
  })
})
