import { useEffect, useState } from "react"
import { useCall } from "@/lib/api/call"
import { bytes } from "@/lib/format"
import { useNav } from "@/lib/nav"
import type { Live } from "../registry"
import { filterGroups, sampleProcs, sortGroups, totals, type AppGroup, type SortKey } from "@/features/taskmgr/procs"
import { Button } from "@/ui/Button"
import { Notice } from "@/ui/Notice"
import { SearchField } from "@/ui/SearchField"
import { Confirm } from "./Confirm"
import { KeptList, useKept } from "./kept"
import { ProcRows } from "./ProcRows"
import { StatusLine } from "./StatusLine"
import { useProcActions } from "./useProcActions"

/** The running apps, live every two seconds: search, sortable columns, the row menu, and a way into Windows' own Task Manager. */
export function RunningSection({ live }: { live: Live }) {
  const procs = useCall<AppGroup[]>("procs_list", {}, sampleProcs, 2000)
  const kept = useKept(procs.res)
  const { note, setNote, ending, setEnding, act, openWindowsTaskManager } = useProcActions(procs.res, procs.reload)
  const [q, setQ] = useState("")
  const [sort, setSort] = useState<{ key: SortKey; dir: "asc" | "desc" }>({ key: "cpu", dir: "desc" })
  const nav = useNav()
  const cores = live.snap?.cpuCores.length || 8

  useEffect(() => {
    if (nav.focus?.startsWith("app:")) setQ(nav.focus.slice(4))
  }, [nav.focus, nav.seq])

  const onSort = (key: SortKey) => setSort((s) => ({ key, dir: s.key === key && s.dir === "desc" ? "asc" : key === "app" ? "asc" : "desc" }))

  return (
    <div className="flex flex-col">
      <div className="flex flex-wrap items-center gap-3 py-4">
        <SearchField value={q} onChange={setQ} placeholder="Search apps and processes" aria-label="Search apps and processes" />
        <Button className="ml-auto" onClick={openWindowsTaskManager}>
          Windows Task Manager
        </Button>
      </div>
      {kept.data && <Summary groups={kept.data} cpu={live.snap?.cpu} />}
      {note && (
        <StatusLine
          text={note.text}
          action={note.retry ? { label: "Do it as admin", onClick: () => (act(note.retry!.t, note.retry!.a, true), setNote(null)) } : undefined}
        />
      )}
      <KeptList kept={kept} what="running apps" onRetry={procs.reload} skeletonRows={8}>
        {(groups) => {
          const shown = sortGroups(filterGroups(groups, q), sort.key, sort.dir)
          return shown.length ? <ProcRows groups={shown} sort={sort} onSort={onSort} cores={cores} onAction={act} /> : <Notice kind="empty" message={`No app matches "${q}".`} action={{ label: "Clear search", onClick: () => setQ("") }} />
        }}
      </KeptList>
      <Confirm
        ask={ending ? { title: `End ${ending.label}?`, body: "Anything not saved in it is lost.", confirm: "End task", cancel: "Keep it running", destructive: true } : null}
        onCancel={() => setEnding(null)}
        onConfirm={() => ending && act(ending, { action: "end" })}
      />
    </div>
  )
}

/** Apps, processes, CPU and memory in use, as one muted line with the numbers in mono. */
function Summary({ groups, cpu }: { groups: AppGroup[]; cpu?: number }) {
  const t = totals(groups)
  const n = (v: string) => <span className="font-mono tabular-nums text-foreground">{v}</span>
  return (
    <p className="pb-3 text-14 text-muted-foreground">
      {n(String(groups.length))} apps, {n(String(t.procs))} processes, CPU {n(`${Math.round(cpu ?? t.cpu)}%`)}, memory {n(bytes(t.memBytes))}
    </p>
  )
}
