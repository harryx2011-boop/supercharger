// The scheduled tasks table: name, folder, state, last and next run, last result, and a row menu
// (Run now, End, Enable or Disable, Delete). shadcn table + dropdown-menu.
import { Fragment, type ReactNode } from "react"
import { DotsThree, Play, Power, Stop, Trash } from "@phosphor-icons/react"
import { DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuLabel, DropdownMenuSeparator, DropdownMenuTrigger } from "@/components/ui/dropdown-menu"
import { IconButton } from "@/components/ui/icon-button"
import { StatusPill } from "@/components/ui/status-pill"
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table"
import { fmtResult, taskActions, type Task, type TaskOp } from "./tasks"

const ICON: Record<TaskOp, ReactNode> = { run: <Play />, end: <Stop />, enable: <Power />, disable: <Power />, delete: <Trash /> }
const COLUMNS = ["Task", "Folder", "State", "Last run", "Last result", "Next run"]
const WIDE_ONLY = "hidden xl:table-cell"
const WIDE: ReadonlySet<string> = new Set(["Folder", "Last result"])

type Props = { tasks: Task[]; busy: string | null; onAct: (t: Task, op: TaskOp) => void }

export function TasksTable({ tasks, busy, onAct }: Props) {
  return (
    <Table>
      <TableHeader>
        <TableRow>
          {COLUMNS.map((c) => (
            <TableHead key={c} className={WIDE.has(c) ? WIDE_ONLY : undefined}>
              {c}
            </TableHead>
          ))}
          <TableHead className="w-12" />
        </TableRow>
      </TableHeader>
      <TableBody>
        {tasks.map((t) => (
          <TableRow key={t.path} data-task={t.path}>
            <TableCell className="max-w-72 whitespace-normal">
              <span className="block truncate font-medium">{t.name}</span>
              {t.author && <span className="block truncate text-xs text-muted-foreground">{t.author}</span>}
            </TableCell>
            <TableCell className={`${WIDE_ONLY} max-w-56 truncate text-sm text-muted-foreground`}>{t.folder}</TableCell>
            <TableCell>
              <StatusPill tone={t.enabled ? "ok" : "idle"} live={false}>
                {t.state}
              </StatusPill>
            </TableCell>
            <TableCell className="tabular whitespace-nowrap text-sm">{t.lastRun ?? "—"}</TableCell>
            <TableCell className={`${WIDE_ONLY} tabular text-sm`}>{fmtResult(t.lastResult)}</TableCell>
            <TableCell className="tabular whitespace-nowrap text-sm">{t.nextRun ?? "—"}</TableCell>
            <TableCell className="text-right">
              <DropdownMenu>
                <DropdownMenuTrigger asChild>
                  <IconButton label={`Actions for ${t.name}`} icon={<DotsThree />} size="sm" className="rounded-full" disabled={busy === t.path} />
                </DropdownMenuTrigger>
                <DropdownMenuContent align="end" className="w-48">
                  <DropdownMenuLabel className="truncate">{t.name}</DropdownMenuLabel>
                  {taskActions(t).map((a) => (
                    <Fragment key={a.op}>
                      {a.op === "delete" && <DropdownMenuSeparator />}
                      <DropdownMenuItem variant={a.destructive ? "destructive" : "default"} disabled={a.disabled} onSelect={() => onAct(t, a.op)}>
                        {ICON[a.op]} {a.label}
                      </DropdownMenuItem>
                    </Fragment>
                  ))}
                </DropdownMenuContent>
              </DropdownMenu>
            </TableCell>
          </TableRow>
        ))}
      </TableBody>
    </Table>
  )
}
