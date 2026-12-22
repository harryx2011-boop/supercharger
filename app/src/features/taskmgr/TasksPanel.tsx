// Scheduled tasks section of the Task Manager tab (plan 2026-11-16-v0.4, Track B): every Windows
// scheduled task with search, an owner filter and a row menu. A delete asks first, saves the
// task's definition, and offers Undo for a few seconds.
import { useEffect, useState } from "react"
import { ArrowClockwise, WarningCircle } from "@phosphor-icons/react"
import { ConfirmDialog } from "@/components/confirm-dialog"
import { Focusable } from "@/components/focusable"
import { Unavailable, SampleMark } from "@/components/res-state"
import { Button } from "@/components/ui/button"
import { EmptyState } from "@/components/ui/empty-state"
import { FilterPill, FilterPillGroup } from "@/components/ui/filter-pill"
import { IconButton } from "@/components/ui/icon-button"
import { Panel } from "@/components/ui/panel"
import { SearchField } from "@/components/ui/search-field"
import { hasData, useCall } from "@/lib/api/call"
import { deleteAsk, filterTasks, outcome, runTask, SCOPES, sampleTasks, type Note, type Scope, type Task, type TaskOp, type Undo } from "./tasks"
import { TasksNote } from "./TasksNote"
import { TasksSkeleton } from "./TasksSkeleton"
import { TasksTable } from "./TasksTable"

export function TasksPanel() {
  const list = useCall<Task[]>("tasks_list", {}, sampleTasks)
  const [kept, setKept] = useState<Task[] | null>(null)
  const [reading, setReading] = useState(false)
  const [q, setQ] = useState("")
  const [scope, setScope] = useState<Scope>("all")
  const [asking, setAsking] = useState<Task | null>(null)
  const [busy, setBusy] = useState<string | null>(null)
  const [note, setNote] = useState<Note | null>(null)

  useEffect(() => {
    if (hasData(list.res)) setKept(list.res.data)
  }, [list.res])

  async function reread() {
    setReading(true)
    await list.reload()
    setReading(false)
  }

  async function perform(t: Task, op: TaskOp) {
    setAsking(null)
    setBusy(t.path)
    const r = await runTask(op, t.path)
    setBusy(null)
    setNote(outcome(r, t.name, op, t.path))
    reread()
  }

  async function undo(u: Undo) {
    setNote(null)
    const r = await runTask("restore", u.path, u.backup)
    setNote(outcome(r, u.path, "restore", u.path))
    reread()
  }

  const act = (t: Task, op: TaskOp) => (op === "delete" ? setAsking(t) : perform(t, op))
  const res = list.res
  const failed = res?.kind === "error" ? res.message : null
  const counts = (s: Scope) => (kept ? filterTasks(kept, "", s).length : undefined)

  const body = () => {
    if (!kept && (!res || reading)) return <TasksSkeleton />
    if (res?.kind === "unbuilt" && !kept) return <Unavailable what="scheduled tasks" compact />
    if (!kept)
      return (
        <EmptyState
          className="border-0 p-4"
          icon={<WarningCircle />}
          title="Could not read scheduled tasks"
          description={failed ?? undefined}
          action={<Button size="sm" className="rounded-full" onClick={reread}>Try again</Button>}
        />
      )
    const shown = filterTasks(kept, q, scope)
    return shown.length ? (
      <div className="max-h-[32rem] overflow-auto">
        <TasksTable tasks={shown} busy={busy} onAct={act} />
      </div>
    ) : (
      <p className="px-5 py-6 text-sm text-muted-foreground">No scheduled task matches.</p>
    )
  }

  return (
    <Focusable id="tasks">
      <Panel
        title="Scheduled tasks"
        description="Everything Windows runs on a timer or at sign-in. Run, stop, turn off or delete a task."
        action={
          <span className="flex items-center gap-2">
            <SampleMark res={res} />
            <IconButton label="Read the list again" icon={<ArrowClockwise className={reading ? "animate-spin motion-reduce:animate-none" : undefined} />} size="sm" className="rounded-full" disabled={reading} onClick={reread} />
          </span>
        }
        flush
      >
        <div className="flex flex-wrap items-center gap-3 border-b px-4 py-3">
          <SearchField value={q} onValueChange={setQ} placeholder="Search scheduled tasks" className="max-w-72" />
          <FilterPillGroup aria-label="Owner">
            {SCOPES.map((s) => (
              <FilterPill key={s.id} pressed={scope === s.id} count={counts(s.id)} onPressedChange={(on) => setScope(on ? s.id : "all")}>
                {s.label}
              </FilterPill>
            ))}
          </FilterPillGroup>
          {kept && failed && <span className="text-sm text-muted-foreground" role="status">Could not refresh the list: {failed}</span>}
        </div>
        {note && <TasksNote key={note.undo?.backup ?? note.text} note={note} onUndo={undo} onExpire={() => setNote((n) => (n?.undo ? null : n))} />}
        {body()}
      </Panel>
      <ConfirmDialog ask={asking && deleteAsk(asking)} onCancel={() => setAsking(null)} onConfirm={() => asking && perform(asking, "delete")} />
    </Focusable>
  )
}
