import { beforeEach, describe, expect, it, vi } from "vitest"

const tauri = { calls: [] as [string, Record<string, unknown>][] }
vi.mock("@tauri-apps/api/core", () => ({ isTauri: () => true, invoke: async (n: string, a: Record<string, unknown>) => (tauri.calls.push([n, a]), { jobId: "j1" }) }))
vi.mock("@tauri-apps/api/event", () => ({ listen: async () => () => {} }))

const { bigMove, bigMoveBack, bigTarget, moveAsk, sampleBig } = await import("./big")

describe("big folders", () => {
  beforeEach(() => void (tauri.calls = []))

  it("U7: the new place is a named folder on the other drive, never its root", () => {
    expect(bigTarget("D:", "Ollama models")).toBe("D:\\Supercharger moves\\Ollama models")
    expect(bigTarget("E:\\", 'bad:name*?"<>|')).toBe("E:\\Supercharger moves\\bad name")
  })

  it("U7: the move says how it works before it runs", () => {
    const [steam] = sampleBig()
    expect(moveAsk(steam, "D:\\Supercharger moves\\Steam").body).toMatch(/own setting/)
    expect(moveAsk({ ...steam, how: "junction" }, "D:\\x").body).toMatch(/link/)
  })

  it("U7: move and move back start their jobs", async () => {
    await bigMove("ollama", "D:\\Supercharger moves\\Ollama models", () => {})
    await bigMoveBack("hf", () => {})
    expect(tauri.calls.map(([n, a]) => [n, a.id, a.target])).toEqual([
      ["storage_big_move", "ollama", "D:\\Supercharger moves\\Ollama models"],
      ["storage_big_move_back", "hf", undefined],
    ])
  })
})
