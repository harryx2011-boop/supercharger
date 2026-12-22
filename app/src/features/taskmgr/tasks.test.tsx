import { beforeEach, describe, expect, it, vi } from "vitest"
import { renderToStaticMarkup } from "react-dom/server"

const tauri = { calls: [] as [string, Record<string, unknown>][] }
vi.mock("@tauri-apps/api/core", () => ({ isTauri: () => true, invoke: async (n: string, a: Record<string, unknown>) => (tauri.calls.push([n, a]), { ok: true, backup: "Sync-1-2.xml" }) }))
vi.mock("@tauri-apps/api/event", () => ({ listen: async () => () => {} }))

const { deleteAsk, filterTasks, fmtResult, runTask, sampleTasks, taskActions, UNDO_MS } = await import("./tasks")
const { TasksTable } = await import("./TasksTable")
const { TasksNote } = await import("./TasksNote")
const { TooltipProvider } = await import("@/components/ui/tooltip")

const html = (el: React.ReactElement) => renderToStaticMarkup(<TooltipProvider>{el}</TooltipProvider>)

describe("scheduled tasks", () => {
  beforeEach(() => void (tauri.calls = []))

  it("S15: search 'edge' shows only rows whose name or path contains it", () => {
    const all = sampleTasks()
    const shown = filterTasks(all, "edge", "all")
    expect(shown.length).toBeGreaterThan(0)
    expect(shown.length).toBeLessThan(all.length)
    expect(shown.every((t) => /edge/i.test(t.name) || /edge/i.test(t.path))).toBe(true)
    expect(all.filter((t) => !shown.includes(t)).every((t) => !/edge/i.test(t.name + t.path))).toBe(true)
    const markup = html(<TasksTable tasks={shown} busy={null} onAct={() => {}} />)
    expect(markup).toContain("MicrosoftEdgeUpdateTaskMachineCore")
    expect(markup).not.toContain("ScheduledDefrag")
  })

  it("S12: the Microsoft and Third-party chips split the list by owner", () => {
    const all = sampleTasks()
    expect(filterTasks(all, "", "microsoft").every((t) => t.microsoft)).toBe(true)
    expect(filterTasks(all, "", "third_party").every((t) => !t.microsoft)).toBe(true)
    expect(filterTasks(all, "", "all")).toHaveLength(all.length)
  })

  it("S15: delete asks in the app's own confirm and says it can be undone", () => {
    const t = sampleTasks().find((x) => !x.microsoft)!
    const ask = deleteAsk(t)
    expect(ask.title).toContain(t.name)
    expect(ask.destructive).toBe(true)
    expect(ask.body).toMatch(/Undo/)
    const ms = deleteAsk(sampleTasks().find((x) => x.microsoft)!)
    expect(ms.body).toMatch(/Microsoft/)
  })

  it("S15: the Undo toast is up for 8 seconds and puts the task back through restore", async () => {
    expect(UNDO_MS).toBe(8000)
    const markup = html(<TasksNote note={{ text: "Deleted Sync Tool.", undo: { path: "\\Vendor\\Sync Tool", backup: "Sync-1-2.xml" } }} onUndo={() => {}} onExpire={() => {}} />)
    expect(markup).toContain("Undo")
    expect(markup).toContain('data-undo-ms="8000"')
    expect(html(<TasksNote note={{ text: "Disabled." }} onUndo={() => {}} onExpire={() => {}} />)).not.toContain("Undo")
    await runTask("restore", "\\Vendor\\Sync Tool", "Sync-1-2.xml")
    expect(tauri.calls).toEqual([["task_set", expect.objectContaining({ op: "restore", path: "\\Vendor\\Sync Tool", backup: "Sync-1-2.xml" })]])
  })

  it("the row menu offers Run, End, Enable or Disable by state, and Delete last", () => {
    const [on, off] = [sampleTasks().find((t) => t.enabled)!, sampleTasks().find((t) => !t.enabled)!]
    expect(taskActions(on).map((a) => a.op)).toEqual(["run", "end", "disable", "delete"])
    expect(taskActions(off).map((a) => a.op)).toEqual(["run", "end", "enable", "delete"])
    expect(taskActions(off).find((a) => a.op === "run")!.disabled).toBe(true)
    expect(taskActions(on)[3].destructive).toBe(true)
  })

  it("the table shows name, folder, state, last run, last result and next run; icon buttons are named", () => {
    const markup = html(<TasksTable tasks={sampleTasks()} busy={null} onAct={() => {}} />)
    for (const h of ["Task", "Folder", "State", "Last run", "Last result", "Next run"]) expect(markup).toContain(`>${h}<`)
    expect(markup).toContain('aria-label="Actions for')
    expect(fmtResult(0)).toBe("OK")
    expect(fmtResult(null)).toBe("—")
    expect(fmtResult(267011)).toBe("0x41303")
    expect(fmtResult(-2147023840)).toBe("0x80070420")
  })
})
