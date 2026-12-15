import { describe, expect, it } from "vitest"
import { ARM_MS, armed, dropById, enqueue } from "./approvals"
import type { Approval } from "./api"

const a = (id: string, expiresT = 9e12): Approval => ({ id, tool: "cpu_lower", description: "Lower one app's priority", argsJson: "{}", agent: "claude_code", expert: false, expiresT })

describe("approval queue (R12)", () => {
  it("adds each request once, in arrival order", () => {
    const q = enqueue(enqueue(enqueue([], [a("x")]), [a("y"), a("x")]), [a("z")])
    expect(q.map((r) => r.id)).toEqual(["x", "y", "z"])
  })

  it("drops answered and expired requests by id, never by position", () => {
    const q = [a("x", 1), a("y"), a("z")]
    expect(dropById(q, "y", 0).map((r) => r.id)).toEqual(["x", "z"])
    expect(dropById(q, "y", 5_000).map((r) => r.id), "x expired while y was being answered").toEqual(["z"])
  })

  it("a request that just appeared cannot be allowed until it has been on screen briefly", () => {
    expect(armed(1_000, 1_000)).toBe(false)
    expect(armed(1_000, 1_000 + ARM_MS - 1)).toBe(false)
    expect(armed(1_000, 1_000 + ARM_MS)).toBe(true)
  })
})
