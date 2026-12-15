import { describe, expect, it } from "vitest"
import { deleteAsk, filterTasks, fmtResult, outcome, taskActions, sampleTasks } from "./tasks"

const task = sampleTasks()[0]

describe("scheduled tasks data (quality-13)", () => {
  it("filters by scope, name or path, and ignores case and padding", () => {
    const list = sampleTasks()
    expect(filterTasks(list, "  DEFRAG ", "all")).toHaveLength(1)
    expect(filterTasks(list, "", "microsoft")).toHaveLength(list.filter((t) => t.microsoft).length)
    expect(filterTasks(list, "", "third_party")).toHaveLength(list.filter((t) => !t.microsoft).length)
    expect(filterTasks(list, "", "all")).toHaveLength(list.length)
  })

  it("prints Windows result codes in hex and leaves a missing one as a dash", () => {
    expect(fmtResult(0)).toBe("OK")
    expect(fmtResult(null)).toBe("—")
    expect(fmtResult(0x80070005)).toBe("0x80070005")
  })

  it("offers Enable or Disable according to the state, and marks Delete destructive", () => {
    expect(taskActions({ ...task, enabled: false }).find((a) => a.op === "enable")).toBeTruthy()
    expect(taskActions(task).find((a) => a.op === "disable" && !a.disabled)).toBeTruthy()
    expect(taskActions(task).find((a) => a.op === "delete")?.destructive).toBe(true)
    expect(taskActions(task).find((a) => a.op === "run")?.disabled).toBe(false)
  })

  it("the delete confirm names the task and says its definition is saved first", () => {
    const ask = deleteAsk(task)
    expect(ask.title).toContain(task.name)
    expect(ask.body).toContain("saved first")
    expect(ask.destructive).toBe(true)
  })

  it("a delete reply with a backup carries Undo; a refusal or failure does not", () => {
    const ok = outcome({ kind: "live", data: { ok: true, backup: "t.xml" } }, "Defrag", "delete", task.path)
    expect(ok).toMatchObject({ text: "Deleted Defrag.", undo: { path: task.path, backup: "t.xml" } })
    const plain = outcome({ kind: "live", data: { ok: true } }, "Defrag", "delete", task.path)
    expect(plain.undo).toBeUndefined()
    const no = outcome({ kind: "live", data: { ok: false, message: "Windows needs administrator rights." } }, "Defrag", "delete", task.path)
    expect(no.undo).toBeUndefined()
    expect(no.text).toContain("administrator")
    expect(outcome({ kind: "unbuilt", name: "task_set" }, "Defrag", "delete", task.path).text).toContain("not available")
    expect(outcome({ kind: "error", message: "service is down" }, "Defrag", "delete", task.path).text).toBe("service is down")
  })
})
