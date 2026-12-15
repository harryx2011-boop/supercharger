import { useEffect, useState } from "react"
import { ArrowClockwise } from "@phosphor-icons/react"
import { hasData, useCall } from "@/lib/api/call"
import { deleteAsk, filterTasks, outcome, runTask, SCOPES, sampleTasks, UNDO_MS, type Note, type Scope, type Task, type TaskOp, type Undo } from "@/features/taskmgr/tasks"
import { Notice } from "@/ui/Notice"
import { RiskFilter } from "@/ui/RiskFilter"
import { RowSkeleton } from "@/ui/RowSkeleton"
import { SearchField } from "@/ui/SearchField"
import { Confirm } from "./Confirm"
import { StatusLine } from "./StatusLine"
import { TaskRows } from "./TaskRows"

/** Every Windows scheduled task, with search, an owner filter and a row menu. A delete asks first, saves the task's definition and offers Undo for 8 s. */
export function TasksSection() {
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
  const options = SCOPES.map((s) => ({ id: s.id, label: kept ? `${s.label} ${filterTasks(kept, "", s.id).length}` : s.label }))

  const body = () => {
    if (!kept && (!res || reading)) return <RowSkeleton count={8} />
    if (res?.kind === "unbuilt" && !kept) return <Notice kind="empty" message="Scheduled tasks arrive with the next Supercharger update." />
    if (!kept) return <Notice kind="error" message={`Could not read scheduled tasks${failed ? `: ${failed}` : "."}`} action={{ label: "Retry", onClick: reread }} />
    const shown = filterTasks(kept, q, scope)
    return shown.length ? (
      <TaskRows tasks={shown} busy={busy} onAct={act} />
    ) : (
      <Notice kind="empty" message="No scheduled task matches." action={{ label: "Clear search", onClick: () => (setQ(""), setScope("all")) }} />
    )
  }

  return (
    <div className="flex flex-col">
      <div className="flex flex-wrap items-center gap-3 py-4">
        <SearchField value={q} onChange={setQ} placeholder="Search scheduled tasks" aria-label="Search scheduled tasks" />
        <RiskFilter label="Owner" options={options} value={scope} onChange={(id) => setScope(id as Scope)} />
        <button
          type="button"
          aria-label="Read the list again"
          disabled={reading}
          onClick={reread}
          className="focus-ring press ml-auto flex size-9 items-center justify-center rounded-sm border border-line-ctl text-foreground transition-colors duration-(--dur-fast) ease-(--ease-out) hover:bg-hover-hi disabled:opacity-50"
        >
          <ArrowClockwise aria-hidden className={reading ? "size-4 animate-spin motion-reduce:animate-none" : "size-4"} />
        </button>
      </div>
      {kept && failed && <Notice kind="error" message={`Could not refresh the list: ${failed}`} action={{ label: "Retry", onClick: reread }} />}
      {note && (
        <StatusLine
          key={note.undo?.backup ?? note.text}
          text={note.text}
          action={note.undo ? { label: "Undo", onClick: () => undo(note.undo!) } : undefined}
          expires={note.undo ? { ms: UNDO_MS, onExpire: () => setNote((n) => (n?.undo ? null : n)) } : undefined}
        />
      )}
      {body()}
      <Confirm ask={asking && deleteAsk(asking)} onCancel={() => setAsking(null)} onConfirm={() => asking && perform(asking, "delete")} />
    </div>
  )
}
