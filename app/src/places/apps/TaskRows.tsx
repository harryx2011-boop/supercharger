import { DotsThree } from "@phosphor-icons/react"
import { DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuLabel, DropdownMenuSeparator, DropdownMenuTrigger } from "@/components/ui/dropdown-menu"
import { fmtResult, taskActions, type Task, type TaskOp } from "@/features/taskmgr/tasks"
import { cn } from "@/lib/utils"
import { Row } from "@/ui/Row"

type Props = { tasks: Task[]; busy: string | null; onAct: (t: Task, op: TaskOp) => void }

const HEAD_GRID = "minmax(0,1fr) 72px 168px 168px 32px"

/** Column names; drawn only while the row's columns sit beside the name (the same 820 px rule as the rows). */
function ColumnHead() {
  return (
    <div className="@container" aria-hidden>
      <div className="hidden h-9 items-center gap-x-5 border-b border-border px-3 text-14 text-muted-foreground @min-[820px]:grid" style={{ gridTemplateColumns: HEAD_GRID }}>
        <span>Task</span>
        <span>State</span>
        <span>Last run</span>
        <span>Next run</span>
        <span />
      </div>
    </div>
  )
}

/** Under 820 px the columns sit below the name, so each date carries its own name there. */
const Under = ({ children }: { children: string }) => <span aria-hidden className="block text-12 text-muted-foreground @min-[820px]:hidden">{children}</span>

/** Each scheduled task as a ruled row: name and owner, folder, state word, last and next run, last result, and the row menu at the right edge (Run now, End, Enable or Disable, Delete). */
export function TaskRows({ tasks, busy, onAct }: Props) {
  return (
    <>
      <ColumnHead />
      {tasks.map((t) => (
        <div key={t.path} data-task={t.path}>
          <Row
            title={<span className="block truncate" title={t.name}>{t.name}</span>}
            sentence={<span className="block truncate" title={t.folder}>{[t.author, t.folder].filter(Boolean).join(", ")}</span>}
            pending={busy === t.path}
            columns={[
              { width: 72, children: <span className={cn("text-14", t.enabled ? "text-foreground" : "text-muted-foreground")}>{t.state}</span> },
              {
                width: 168,
                children: (
                  <span className="block text-14">
                    <Under>Last run</Under>
                    <span className="block truncate font-mono text-12 tabular-nums">{t.lastRun ?? "—"}</span>
                    <span className="block text-muted-foreground">Result {fmtResult(t.lastResult)}</span>
                  </span>
                ),
              },
              {
                width: 168,
                children: (
                  <span className="block">
                    <Under>Next run</Under>
                    <span className="block truncate font-mono text-12 tabular-nums">{t.nextRun ?? "—"}</span>
                  </span>
                ),
              },
            ]}
            control={
              <DropdownMenu>
                <DropdownMenuTrigger
                  aria-label={`Actions for ${t.name}`}
                  disabled={busy === t.path}
                  className="focus-ring press flex size-8 items-center justify-center rounded-sm text-muted-foreground transition-colors duration-(--dur-fast) ease-(--ease-out) hover:bg-hover-hi hover:text-foreground disabled:opacity-50"
                >
                  <DotsThree aria-hidden weight="bold" className="size-5" />
                </DropdownMenuTrigger>
                <DropdownMenuContent align="end" className="w-48">
                  <DropdownMenuLabel className="truncate">{t.name}</DropdownMenuLabel>
                  {taskActions(t).map((a) => (
                    <div key={a.op}>
                      {a.op === "delete" && <DropdownMenuSeparator />}
                      <DropdownMenuItem variant={a.destructive ? "destructive" : "default"} disabled={a.disabled} onSelect={() => onAct(t, a.op)}>
                        {a.label}
                      </DropdownMenuItem>
                    </div>
                  ))}
                </DropdownMenuContent>
              </DropdownMenu>
            }
          />
        </div>
      ))}
    </>
  )
}
