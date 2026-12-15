import { Fragment, useState } from "react"
import { CaretDown, CaretRight, CaretUp } from "@phosphor-icons/react"
import type { AppGroup, Proc, SortKey } from "@/features/taskmgr/procs"
import { cn } from "@/lib/utils"
import { ProcMenu } from "./ProcMenu"
import { isBusy, PROC_COLUMNS, PROC_GRID, type MenuAction, type ProcRow, type Target } from "./proc-columns"

type Sort = { key: SortKey; dir: "asc" | "desc" }
type Props = { groups: AppGroup[]; sort: Sort; onSort: (key: SortKey) => void; cores: number; onAction: (t: Target, a: MenuAction) => void }

const LINE = "grid items-center gap-x-4 border-b border-border px-3"

/** The six readings of one line, mono and right-aligned; a heavy one is bright, the rest muted. */
function Readings({ g }: { g: ProcRow }) {
  return (
    <>
      {PROC_COLUMNS.map((c) => (
        <span key={c.key} className={cn("text-right font-mono text-14 tabular-nums", isBusy(c, g) ? "text-foreground" : "text-muted-foreground")}>
          {c.cell(g)}
        </span>
      ))}
    </>
  )
}

function ProcLine({ p, cores, onAction }: { p: Proc; cores: number; onAction: Props["onAction"] }) {
  return (
    <div data-proc-row className={cn(LINE, "min-h-11 bg-card")} style={{ gridTemplateColumns: PROC_GRID }}>
      <span className="min-w-0 truncate pl-7 text-14 text-fg-2" title={`${p.name} (${p.pid})`}>
        {p.name} <span className="font-mono text-12 tabular-nums text-muted-foreground">{p.pid}</span>
      </span>
      <Readings g={p} />
      <ProcMenu target={{ label: `${p.name} (${p.pid})`, pids: [p] }} cores={cores} onAction={onAction} />
    </div>
  )
}

/** Apps grouped like Windows' Task Manager: sortable columns, a group opens to its processes, the actions sit at the right edge. */
export function ProcRows({ groups, sort, onSort, cores, onAction }: Props) {
  const [open, setOpen] = useState<Set<string>>(new Set())
  const flip = (app: string) =>
    setOpen((s) => {
      const n = new Set(s)
      if (!n.delete(app)) n.add(app)
      return n
    })
  const head = (key: SortKey, label: string, right: boolean) => (
    <span role="columnheader" aria-sort={sort.key === key ? (sort.dir === "asc" ? "ascending" : "descending") : "none"} className={cn(right && "text-right")}>
      <button type="button" onClick={() => onSort(key)} className={cn("focus-ring inline-flex items-center gap-1 text-14 hover:text-foreground", sort.key === key ? "text-foreground" : "text-muted-foreground")}>
        {label}
        {sort.key === key && (sort.dir === "asc" ? <CaretUp aria-hidden className="size-3" /> : <CaretDown aria-hidden className="size-3" />)}
      </button>
    </span>
  )
  return (
    <div role="table" aria-label="Running apps">
      <div role="row" className={cn(LINE, "h-10")} style={{ gridTemplateColumns: PROC_GRID }}>
        {head("app", "Name", false)}
        {PROC_COLUMNS.map((c) => (
          <Fragment key={c.key}>{head(c.key, c.label, true)}</Fragment>
        ))}
        <span />
      </div>
      {groups.map((g) => {
        const many = g.pids.length > 1
        const isOpen = open.has(g.app)
        return (
          <Fragment key={g.app}>
            <div role="row" data-proc-row className={cn(LINE, "min-h-12 transition-colors duration-(--dur-fast) ease-(--ease-out) hover:bg-card")} style={{ gridTemplateColumns: PROC_GRID }}>
              <button
                type="button"
                onClick={() => many && flip(g.app)}
                aria-expanded={many ? isOpen : undefined}
                title={g.app}
                className={cn("focus-ring flex min-w-0 items-center gap-2 text-left text-16", !many && "cursor-default")}
              >
                {many ? isOpen ? <CaretDown aria-hidden className="size-3.5 shrink-0" /> : <CaretRight aria-hidden className="size-3.5 shrink-0" /> : <span className="w-3.5 shrink-0" />}
                <span className="truncate">{g.app}</span>
                {many && <span className="shrink-0 font-mono text-12 tabular-nums text-muted-foreground">{g.pids.length}</span>}
              </button>
              <Readings g={g} />
              <ProcMenu target={{ label: g.app, pids: g.pids }} cores={cores} onAction={onAction} />
            </div>
            {isOpen && g.pids.map((p) => <ProcLine key={p.pid} p={p} cores={cores} onAction={onAction} />)}
          </Fragment>
        )
      })}
    </div>
  )
}
