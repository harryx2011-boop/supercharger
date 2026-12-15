/// <reference types="node" />
import { readdirSync, readFileSync } from "node:fs"
import { join } from "node:path"
import { fileURLToPath } from "node:url"
import { beforeEach, describe, expect, it, vi } from "vitest"
import { renderToStaticMarkup } from "react-dom/server"

const tauri = { calls: [] as [string, Record<string, unknown>][] }
vi.mock("@tauri-apps/api/core", () => ({ isTauri: () => true, invoke: async (n: string, a: Record<string, unknown>) => (tauri.calls.push([n, a]), { ok: true }) }))
vi.mock("@tauri-apps/api/event", () => ({ listen: async () => () => {} }))

const { default: Place } = await import("./Place")
const { ChangeRows } = await import("./ChangeRows")
const { PointRows } = await import("./PointRows")
const { AutostartRow } = await import("./AutostartRow")
const { sampleSafety, splitSafety } = await import("@/features/safety/safety")
type E = ReturnType<typeof sampleSafety>[number]

const e = (id: string, t: number, extra: Partial<E> = {}): E => ({ id, t, source: "tweaks", title: `Change ${id}`, detail: "Game Mode on", undo: { needsAdmin: true }, undone: false, ...extra })
const count = (html: string, text: string) => html.split(text).length - 1

describe("Safety place", () => {
  beforeEach(() => void (tauri.calls = []))

  it("S25: the sections are Changes, Restore points and Start with Windows, in that order", () => {
    const html = renderToStaticMarkup(<Place live={{} as never} />)
    const heads = [...html.matchAll(/<h2[^>]*>([^<]*)<\/h2>/g)].map((m) => m[1])
    expect(heads).toEqual(["Changes", "Restore points", "Start with Windows"])
  })

  it("S25: the tweak history is not rendered here, in the markup or the code (it is the History tab of Optimize)", () => {
    const html = renderToStaticMarkup(<Place live={{} as never} />)
    expect(html).not.toMatch(/History/)
    const dir = fileURLToPath(new URL(".", import.meta.url))
    const own = readdirSync(dir).filter((f) => /\.tsx?$/.test(f) && !/\.test\./.test(f))
    expect(own.length).toBeGreaterThan(3)
    for (const f of own) expect(readFileSync(join(dir, f), "utf8"), f).not.toMatch(/HistoryPanel|features\/tweaks/)
  })

  it("S22: no marker, sparkle, blur or card box in the place", () => {
    const html = renderToStaticMarkup(<Place live={{} as never} />)
    expect(html).not.toMatch(/Sample data|sparkle|backdrop/i)
  })

  it("the place pads itself with the gutter and draws no title", () => {
    const html = renderToStaticMarkup(<Place live={{} as never} />)
    expect(html).toContain("px-(--gutter)")
    expect(html).not.toMatch(/<h1/)
  })

  it("loading shows ruled skeleton rows in each section", () => {
    const html = renderToStaticMarkup(<Place live={{} as never} />)
    expect(count(html, 'aria-label="Loading"')).toBe(3)
  })
})

describe("Changes rows", () => {
  it("U5: one row per change with when, what and Undo; an undone one says Undone and has no button", () => {
    const html = renderToStaticMarkup(<ChangeRows entries={[e("a", 100), e("b", 200, { undone: true }), e("c", 300)]} busy={null} onUndo={() => {}} />)
    expect(html.match(/data-undo-id="/g)).toHaveLength(2)
    expect(html).toContain("Undone")
    expect(html).toContain("Change c")
    expect(html).toContain("Tweak · Game Mode on")
  })

  it("an entry with nothing to undo has no Undo and no Undone word", () => {
    const html = renderToStaticMarkup(<ChangeRows entries={[e("a", 100, { undo: undefined })]} busy={null} onUndo={() => {}} />)
    expect(html).not.toContain("data-undo-id")
    expect(html).not.toContain("Undone")
  })

  it("the Undo of the busy entry is disabled", () => {
    const html = renderToStaticMarkup(<ChangeRows entries={[e("a", 100)]} busy="a" onUndo={() => {}} />)
    expect(html).toMatch(/<button[^>]*disabled=""[^>]*data-undo-id="a"|<button[^>]*data-undo-id="a"[^>]*disabled=""/)
    expect(renderToStaticMarkup(<ChangeRows entries={[e("a", 100)]} busy={null} onUndo={() => {}} />)).not.toContain('disabled=""')
  })

  it("empty says so in one ruled line", () => {
    const html = renderToStaticMarkup(<ChangeRows entries={[]} busy={null} onUndo={() => {}} />)
    expect(html).toContain("Supercharger has not changed anything yet.")
  })

  it("U5: a file name in an entry is shown as text, not markup", () => {
    const html = renderToStaticMarkup(<ChangeRows entries={[e("x", 1, { title: "<img src=x onerror=alert(1)>" })]} busy={null} onUndo={() => {}} />)
    expect(html).not.toContain("<img")
  })

  it("a 200-character title does not break the row (it truncates)", () => {
    const html = renderToStaticMarkup(<ChangeRows entries={[e("x", 1, { title: "W".repeat(200) })]} busy={null} onUndo={() => {}} />)
    expect(html).toContain("W".repeat(200))
    expect(html).toContain("truncate")
  })
})

describe("Restore points rows", () => {
  it("lists restore points as rows with their date, newest first", () => {
    const { points } = splitSafety([e("rp1", 100, { source: "restore_point", undo: undefined, title: "Before tweaks A" }), e("rp2", 300, { source: "restore_point", undo: undefined, title: "Before tweaks B" })])
    const html = renderToStaticMarkup(<PointRows points={points} />)
    expect(html.indexOf("Before tweaks B")).toBeLessThan(html.indexOf("Before tweaks A"))
  })

  it("50 restore points are 50 rows", () => {
    const points = Array.from({ length: 50 }, (_, i) => e(`rp${i}`, i, { source: "restore_point", undo: undefined, title: `Point ${i}` }))
    expect(count(renderToStaticMarkup(<PointRows points={points} />), "<li")).toBe(50)
  })

  it("none yet is one ruled line", () => {
    expect(renderToStaticMarkup(<PointRows points={[]} />)).toContain("No restore points yet.")
  })
})

describe("Start with Windows row", () => {
  it("shows the state word On beside the switch, and Off when off", () => {
    expect(renderToStaticMarkup(<AutostartRow on busy={false} onChange={() => {}} />)).toMatch(/>On</)
    const off = renderToStaticMarkup(<AutostartRow on={false} busy={false} onChange={() => {}} />)
    expect(off).toMatch(/>Off</)
    expect(off).toContain('aria-label="Start with Windows"')
  })
})
