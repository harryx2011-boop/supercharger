import { describe, expect, it, vi } from "vitest"

const tauri = { calls: [] as [string, Record<string, unknown>][] }
vi.mock("@tauri-apps/api/core", () => ({ isTauri: () => true, invoke: async (n: string, a: Record<string, unknown>) => (tauri.calls.push([n, a]), { ok: true }) }))
vi.mock("@tauri-apps/api/event", () => ({ listen: async () => () => {} }))

const { SKIP_OPTIMIZE_LABEL, activeLine, backLabel, parseTriggers, profileChanges, sampleProfiles, saveProfiles } = await import("./profiles")

describe("profiles sheet", () => {
  it("U8: undo names the dial level the switch replaced (previous is a level, not a profile id)", () => {
    const p = sampleProfiles()
    expect(backLabel({ ...p, active: { ...p.active!, previous: "balanced" } })).toBe("Back to Balanced")
    expect(backLabel({ ...p, active: { ...p.active!, previous: undefined } })).toBe("Undo the switch")
  })

  it("U8: the profiles sheet saves through profiles_set", async () => {
    const p = sampleProfiles()
    const draft = { ...p, profiles: p.profiles.map((x) => (x.id === "gaming" ? { ...x, level: "surge" as const } : x)) }
    await saveProfiles(draft)
    expect(tauri.calls).toHaveLength(1)
    const [name, args] = tauri.calls[0]
    expect(name).toBe("profiles_set")
    expect(args.enabled).toBe(true)
    expect((args.profiles as { id: string; level: string }[]).find((x) => x.id === "gaming")?.level).toBe("surge")
    expect(args).not.toHaveProperty("active")
  })

  it("U8: the sheet lists what Save will change before it saves", () => {
    const p = sampleProfiles()
    const gaming = p.profiles.find((x) => x.id === "gaming")!
    const after = { ...p, enabled: false, profiles: p.profiles.map((x) => (x.id === "gaming" ? { ...x, level: "surge" as const, pauseCleaner: !gaming.pauseCleaner } : x)) }
    const lines = profileChanges(p, after)
    expect(lines).toContain("Profiles stop switching on their own")
    expect(lines.some((l) => l.startsWith("Gaming") && l.includes("Surge"))).toBe(true)
    expect(profileChanges(p, p)).toEqual([])
  })

  it("U8: the cleaner switch says what it does, the one Optimize run when a Surge profile turns on", () => {
    expect(SKIP_OPTIMIZE_LABEL).toBe("Skips the Optimize run when it turns on")
    const p = sampleProfiles()
    const gaming = p.profiles.find((x) => x.id === "gaming")!
    const flip = (on: boolean) => ({ ...p, profiles: p.profiles.map((x) => (x.id === "gaming" ? { ...x, pauseCleaner: on } : x)) })
    expect(gaming.pauseCleaner).toBe(true)
    expect(profileChanges(p, flip(false))).toEqual(["Gaming no longer skips the Optimize run when it turns on"])
    expect(profileChanges(flip(false), p)).toEqual(["Gaming skips the Optimize run when it turns on"])
  })

  it("U8: trigger apps are typed as a list of program names", () => {
    expect(parseTriggers("python.exe, ollama.exe\nLM Studio.exe,, Python.exe ")).toEqual(["python.exe", "ollama.exe", "LM Studio.exe"])
  })

  it("U8: the active profile shows what it is on for", () => {
    const p = sampleProfiles()
    expect(activeLine(p)).toMatch(/^Gaming is on for Fortnite since /)
    expect(activeLine({ ...p, active: null })).toBeNull()
  })
})
