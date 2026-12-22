import { beforeEach, describe, expect, it, vi } from "vitest"
import { renderToStaticMarkup } from "react-dom/server"

const tauri = { calls: [] as [string, Record<string, unknown>][] }
vi.mock("@tauri-apps/api/core", () => ({ isTauri: () => true, invoke: async (n: string, a: Record<string, unknown>) => (tauri.calls.push([n, a]), { ok: true }) }))
vi.mock("@tauri-apps/api/event", () => ({ listen: async () => () => {} }))

const { canUndo, sampleSafety, splitSafety, undoAsk, undoEntry, undoSaid } = await import("./safety")
const { SafetyList } = await import("./SafetyList")
type E = ReturnType<typeof sampleSafety>[number]

const e = (id: string, t: number, extra: Partial<E> = {}): E => ({ id, t, source: "tweaks", title: `Change ${id}`, detail: "Game Mode on", undo: { needsAdmin: true }, undone: false, ...extra })

describe("safety page", () => {
  beforeEach(() => void (tauri.calls = []))

  it("U5: Safety lists entries newest first with Undo, and restore points apart", () => {
    const { changes, points } = splitSafety([e("a", 100), e("rp", 300, { source: "restore_point", undo: undefined }), e("b", 200)])
    expect(changes.map((x) => x.id)).toEqual(["b", "a"])
    expect(points.map((x) => x.id)).toEqual(["rp"])
  })

  it("U5: an entry already undone, or with nothing to undo, has no Undo", () => {
    expect(canUndo(e("a", 1))).toBe(true)
    expect(canUndo(e("a", 1, { undone: true }))).toBe(false)
    expect(canUndo(e("a", 1, { undo: undefined }))).toBe(false)
  })

  it("U5: the list renders an Undo button per undoable entry", () => {
    const html = renderToStaticMarkup(<SafetyList entries={[e("a", 100), e("b", 200, { undone: true }), e("c", 300)]} busy={null} onUndo={() => {}} />)
    expect(html.match(/data-undo-id="/g)).toHaveLength(2)
    expect(html).toContain("Undone")
    expect(html).toContain("Change c")
  })

  it("U5: Undo says what goes back first, then calls safety_undo with the entry id", async () => {
    expect(undoAsk(e("a", 1)).body).toMatch(/Windows will ask for permission/)
    await undoEntry("a")
    expect(tauri.calls.map(([n, a]) => [n, a.id])).toEqual([["safety_undo", "a"]])
  })

  it("U5: a file name in an entry is shown as text, not markup", () => {
    const html = renderToStaticMarkup(<SafetyList entries={[e("x", 1, { title: "<img src=x onerror=alert(1)>" })]} busy={null} onUndo={() => {}} />)
    expect(html).not.toContain("<img")
  })

  it("U5: an undo that worked says so even when the entry needed admin rights", () => {
    const x = e("a", 1, { title: "3 tweaks" })
    expect(undoSaid(x, { kind: "live", data: { ok: true, needsAdmin: true } })).toBe("3 tweaks is undone.")
    expect(undoSaid(x, { kind: "live", data: { ok: false, needsAdmin: true } })).toBe("Windows needs admin rights to undo this.")
    expect(undoSaid(x, { kind: "live", data: { ok: false, message: "cancelled" } })).toBe("You said no to the Windows prompt, so nothing changed.")
    expect(undoSaid(x, { kind: "error", message: "cancelled" })).toBe("You said no to the Windows prompt, so nothing changed.")
    expect(undoSaid(x, { kind: "live", data: { ok: false } })).toBe("Windows refused the undo.")
  })
})
