import { describe, expect, it } from "vitest"
import { moveJobs } from "./moveJobs"

describe("big-folder move jobs (UI review #7)", () => {
  it("outlive the panel and block a second move of a folder still moving", () => {
    const seen: number[] = []
    const unsub = moveJobs.subscribe(() => seen.push(1))
    expect(moveJobs.tryStart("steam-1")).toBe(true)
    moveJobs.progress("steam-1", { phase: "copy", done: false, bytes: 10 } as never)
    unsub()

    expect(moveJobs.tryStart("steam-1")).toBe(false)
    expect(moveJobs.get().jobs["steam-1"]).toMatchObject({ bytes: 10 })
    moveJobs.progress("steam-1", { done: true, ok: true } as never, "Steam library is moved.")
    expect(moveJobs.get().note).toBe("Steam library is moved.")
    expect(moveJobs.tryStart("steam-1")).toBe(true)
    expect(seen.length).toBeGreaterThan(0)
  })
})
