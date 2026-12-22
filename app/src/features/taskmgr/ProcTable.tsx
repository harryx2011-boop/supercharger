// The process table (plan Q78): apps grouped like Windows' Task Manager, sortable columns, a
// group opens to its processes. Busy cells glow yellow in proportion to their share, the
// way Windows shades heavy rows. Built on shadcn table; the row menu is shadcn dropdown-menu.
import { Fragment, useState } from "react"
import { CaretDown, CaretRight, CaretUp, DotsThree } from "@phosphor-icons/react"
import { Button } from "@/components/ui/button"
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table"
import { bytes, rate } from "@/lib/format"
import { cn } from "@/lib/utils"
import type { AppGroup, Proc, SortKey } from "./procs"
import { RowMenu, type MenuAction, type Target } from "./RowMenu"

type Row = AppGroup | Proc
type Col = { key: SortKey; label: string; cell: (g: Row) => string; heat?: (g: Row) => number }

const pct = (v: number | null) => (v === null ? "—" : `${v.toFixed(1)}%`)
const disk = (g: Row) => ("diskBps" in g ? g.diskBps : g.diskReadBps === null ? null : g.diskReadBps + (g.diskWriteBps ?? 0))
const net = (g: Row) => (g.netRxBps === null ? null : g.netRxBps + (g.netTxBps ?? 0))
const GB = 1024 ** 3

const COLS: Col[] = [
  { key: "cpu", label: "CPU", cell: (g) => pct(g.cpu), heat: (g) => g.cpu / 50 },
  { key: "memBytes", label: "Memory", cell: (g) => bytes(g.memBytes), heat: (g) => g.memBytes / (4 * GB) },
  { key: "gpuPct", label: "GPU", cell: (g) => pct(g.gpuPct), heat: (g) => (g.gpuPct ?? 0) / 60 },
  { key: "vramBytes", label: "VRAM", cell: (g) => bytes(g.vramBytes) },
  { key: "diskBps", label: "Disk", cell: (g) => rate(disk(g)) },
  { key: "netRxBps", label: "Network", cell: (g) => rate(net(g)) },
]

/** A cell's tint: up to 28 % yellow, never more, so the numbers stay readable. */
const heatStyle = (h: number) => (h > 0.02 ? { background: `color-mix(in oklch, var(--primary) ${Math.min(28, h * 28).toFixed(0)}%, transparent)` } : undefined)

type Props = {
  groups: AppGroup[]
  sort: { key: SortKey; dir: "asc" | "desc" }
  onSort: (key: SortKey) => void
  cores: number
  onAction: (t: Target, a: MenuAction) => void
}

export function ProcTable({ groups, sort, onSort, cores, onAction }: Props) {
  const [open, setOpen] = useState<Set<string>>(new Set())
  const flip = (app: string) =>
    setOpen((s) => {
      const n = new Set(s)
      if (!n.delete(app)) n.add(app)
      return n
    })
  const head = (key: SortKey, label: string, right = true) => (
    <TableHead className={cn(right && "text-right")} aria-sort={sort.key === key ? (sort.dir === "asc" ? "ascending" : "descending") : "none"}>
      <button type="button" onClick={() => onSort(key)} className={cn("inline-flex items-center gap-1 hover:text-foreground", sort.key === key && "text-foreground")}>
        {label}
        {sort.key === key && (sort.dir === "asc" ? <CaretUp className="size-3" /> : <CaretDown className="size-3" />)}
      </button>
    </TableHead>
  )
  const menu = (t: Target, name: string) => (
    <RowMenu target={t} cores={cores} onAction={onAction}>
      <Button variant="ghost" size="icon-sm" aria-label={`Actions for ${name}`} className="rounded-full">
        <DotsThree />
      </Button>
    </RowMenu>
  )

  return (
    <Table>
      <TableHeader>
        <TableRow>
          {head("app", "Name", false)}
          {COLS.map((c) => <Fragment key={c.key}>{head(c.key, c.label)}</Fragment>)}
          <TableHead className="w-10" />
        </TableRow>
      </TableHeader>
      <TableBody>
        {groups.map((g) => {
          const many = g.pids.length > 1
          const isOpen = open.has(g.app)
          return (
            <Fragment key={g.app}>
              <TableRow>
                <TableCell className="max-w-72">
                  <button type="button" onClick={() => many && flip(g.app)} className="flex min-w-0 items-center gap-1.5 text-left" aria-expanded={many ? isOpen : undefined}>
                    {many ? isOpen ? <CaretDown className="size-3.5 shrink-0" /> : <CaretRight className="size-3.5 shrink-0" /> : <span className="w-3.5 shrink-0" />}
                    <span className="truncate font-medium">{g.app}</span>
                    {many && <span className="tabular shrink-0 text-xs text-muted-foreground">({g.pids.length})</span>}
                  </button>
                </TableCell>
                {COLS.map((c) => (
                  <TableCell key={c.key} className="tabular text-right transition-[background] duration-700" style={c.heat && heatStyle(c.heat(g))}>
                    {c.cell(g)}
                  </TableCell>
                ))}
                <TableCell className="p-1">{menu({ label: g.app, pids: g.pids }, g.app)}</TableCell>
              </TableRow>
              {isOpen &&
                g.pids.map((p) => (
                  <TableRow key={p.pid} className="text-muted-foreground">
                    <TableCell className="max-w-72 pl-9">
                      <span className="truncate">{p.name}</span> <span className="tabular text-xs">· {p.pid}</span>
                    </TableCell>
                    {COLS.map((c) => (
                      <TableCell key={c.key} className="tabular text-right">{c.cell(p)}</TableCell>
                    ))}
                    <TableCell className="p-1">{menu({ label: `${p.name} (${p.pid})`, pids: [p] }, `${p.name} ${p.pid}`)}</TableCell>
                  </TableRow>
                ))}
            </Fragment>
          )
        })}
      </TableBody>
    </Table>
  )
}
