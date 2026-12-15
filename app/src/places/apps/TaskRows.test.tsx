import { beforeEach, describe, expect, it, vi } from "vitest"
import { renderToStaticMarkup } from "react-dom/server"

const tauri = { calls: [] as [string, Record<string, unknown>][] }
vi.mock("@tauri-apps/api/core", () => ({ isTauri: () => true, invoke: async (n: string, a: Record<string, unknown>) => (tauri.calls.push([n, a]), { ok: true, backup: "Sync-1-2.xml" }) }))
vi.mock("@tauri-apps/api/event", () => ({ listen: async () => () => {} }))

const { deleteAsk, filterTasks, fmtResult, runTask, sampleTasks, taskActions, UNDO_MS } = await import("@/features/taskmgr/tasks")
const { TaskRows } = await import("./TaskRows")
const { StatusLine } = await import("./StatusLine")

describe("scheduled tasks", () => {
  beforeEach(() => void (tauri.calls = []))

  it("S16: search edge shows only rows whose name or path contains it", () => {
    const all = sampleTasks()
    const shown = filterTasks(all, "edge", "all")
    expect(shown.length).toBeGreaterThan(0)
    expect(shown.length).toBeLessThan(all.length)
    const markup = renderToStaticMarkup(<TaskRows tasks={shown} busy={null} onAct={() => {}} />)
    expect(markup).toContain("MicrosoftEdgeUpdateTaskMachineCore")
    expect(markup).not.toContain("ScheduledDefrag")
  })

  it("S16: the owner filter splits the list into Microsoft and Third-party", () => {
    const all = sampleTasks()
    expect(filterTasks(all, "", "microsoft").every((t) => t.microsoft)).toBe(true)
    expect(filterTasks(all, "", "third_party").every((t) => !t.microsoft)).toBe(true)
    expect(filterTasks(all, "", "all")).toHaveLength(all.length)
  })

  it("S16: delete asks first and says it can be undone", () => {
    const t = sampleTasks().find((x) => !x.microsoft)!
    const ask = deleteAsk(t)
    expect(ask.title).toContain(t.name)
    expect(ask.destructive).toBe(true)
    expect(ask.body).toMatch(/Undo/)
    expect(deleteAsk(sampleTasks().find((x) => x.microsoft)!).body).toMatch(/Microsoft/)
  })

  it("S16: the Undo line is up for 8 seconds and puts the task back through restore", async () => {
    expect(UNDO_MS).toBe(8000)
    const markup = renderToStaticMarkup(<StatusLine text="Deleted Sync Tool." action={{ label: "Undo", onClick: () => {} }} expires={{ ms: UNDO_MS, onExpire: () => {} }} />)
    expect(markup).toContain("Undo")
    expect(markup).toContain('data-undo-ms="8000"')
    await runTask("restore", "\\Vendor\\Sync Tool", "Sync-1-2.xml")
    expect(tauri.calls).toEqual([["task_set", expect.objectContaining({ op: "restore", path: "\\Vendor\\Sync Tool", backup: "Sync-1-2.xml" })]])
  })

  it("S16: the row menu offers Run, End, Enable or Disable by state, and Delete last", () => {
    const [on, off] = [sampleTasks().find((t) => t.enabled)!, sampleTasks().find((t) => !t.enabled)!]
    expect(taskActions(on).map((a) => a.op)).toEqual(["run", "end", "disable", "delete"])
    expect(taskActions(off).map((a) => a.op)).toEqual(["run", "end", "enable", "delete"])
    expect(taskActions(off).find((a) => a.op === "run")!.disabled).toBe(true)
    expect(taskActions(on)[3].destructive).toBe(true)
  })

  it("S16: a row shows the name, state, last run, last result and next run, and its menu button is named", () => {
    const markup = renderToStaticMarkup(<TaskRows tasks={sampleTasks()} busy={null} onAct={() => {}} />)
    expect(markup).toContain('aria-label="Actions for')
    expect(markup).toContain("Result OK")
    for (const h of ["Task", "State", "Last run", "Next run"]) expect(markup).toContain(`>${h}<`)
    expect(fmtResult(0)).toBe("OK")
    expect(fmtResult(null)).toBe("—")
    expect(fmtResult(267011)).toBe("0x41303")
    expect(fmtResult(-2147023840)).toBe("0x80070420")
  })
})
