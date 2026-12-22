// Task Manager tab (plan Q76-Q81): Supercharger's own Windows-like Task Manager, live every
// two seconds, plus startup apps, services (v0.3 goal 13) and Windows' own Task Manager.
import { useEffect, useState } from "react"
import { ArrowSquareOut } from "@phosphor-icons/react"
import { openPath } from "@tauri-apps/plugin-opener"
import { Resolved, SampleMark } from "@/components/res-state"
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@/components/ui/alert-dialog"
import { Button } from "@/components/ui/button"
import { Panel } from "@/components/ui/panel"
import { SearchField } from "@/components/ui/search-field"
import { hasData, inBrowser, useCall } from "@/lib/api/call"
import { useNav } from "@/lib/nav"
import { bytes } from "@/lib/format"
import type { useLive } from "@/lib/use-live"
import { actOnEach, filterGroups, procAction, sampleProcs, sortGroups, stillRunning, totals, type AppGroup, type SortKey } from "./procs"
import { ProcTable } from "./ProcTable"
import type { MenuAction, Target } from "./RowMenu"
import { AppsPanel } from "./AppsPanel"
import { ServicesPanel } from "./ServicesPanel"
import { StartupPanel } from "./StartupPanel"
import { TasksPanel } from "./TasksPanel"

const VERB: Record<MenuAction["action"], string> = { end: "Ended", trim: "Trimmed", priority: "Set the priority of", affinity: "Set the cores of", open_location: "Opened the folder of" }

export function TaskManagerScreen({ live }: { live: ReturnType<typeof useLive> }) {
  const procs = useCall<AppGroup[]>("procs_list", {}, sampleProcs, 2000)
  const [q, setQ] = useState("")
  const [sort, setSort] = useState<{ key: SortKey; dir: "asc" | "desc" }>({ key: "cpu", dir: "desc" })
  const [note, setNote] = useState<{ text: string; retry?: { t: Target; a: MenuAction } } | null>(null)
  const [ending, setEnding] = useState<Target | null>(null)
  const cores = live.snap?.cpuCores.length || 8
  const nav = useNav()

  useEffect(() => {
    if (nav.focus?.startsWith("app:")) setQ(nav.focus.slice(4))
  }, [nav.focus, nav.seq])

  const onSort = (key: SortKey) => setSort((s) => ({ key, dir: s.key === key && s.dir === "desc" ? "asc" : key === "app" ? "asc" : "desc" }))

  useEffect(() => {
    const retry = note?.retry
    if (!retry || !hasData(procs.res)) return
    if (stillRunning(retry.t.pids, procs.res.data).length < retry.t.pids.length) setNote((n) => (n?.retry === retry ? { text: n.text } : n))
  }, [procs.res, note])

  async function act(t: Target, a: MenuAction, elevated = false) {
    // End task loses unsaved work: it always goes through the confirm dialog first.
    if (a.action === "end" && !elevated && ending !== t) return setEnding(t)
    setEnding(null)
    const fresh = await procs.reload()
    if (!hasData(fresh)) return setNote({ text: `Could not check that ${t.label} is still running, so nothing changed.` })
    const live = stillRunning(t.pids, fresh.data)
    if (!live.length) return setNote({ text: `${t.label} is no longer running.` })
    const pids = a.action === "open_location" ? live.slice(0, 1) : live
    const o = await actOnEach(pids, elevated, (p) => procAction({ pid: p.pid, exe: p.exe, ...a, elevated }))
    if (o.stop) return setNote({ text: o.stop })
    const failed = o.failed.length ? ` ${o.failed.length} could not be changed: ${o.failed[0]}.` : ""
    if (o.needsAdmin.length) setNote({ text: `${t.label} runs as admin, so Windows will ask for permission.${failed}`, retry: { t: { label: t.label, pids: o.needsAdmin }, a } })
    else if (!o.done) setNote({ text: o.failed[0] ?? `Windows refused the change to ${t.label}.` })
    else setNote({ text: `${VERB[a.action]} ${t.label}.${failed}` })
    procs.reload()
  }

  async function openWindowsTaskManager() {
    if (inBrowser()) return setNote({ text: "Opens Windows' Task Manager from the Supercharger window. Shortcut: Ctrl + Shift + Esc." })
    try {
      await openPath("C:\\Windows\\System32\\Taskmgr.exe")
    } catch {
      setNote({ text: "Windows' Task Manager could not be opened from here. Press Ctrl + Shift + Esc." })
    }
  }

  return (
    <div className="flex flex-col gap-6">
      <Resolved res={procs.res} what="running apps">
        {(groups) => {
          const shown = sortGroups(filterGroups(groups, q), sort.key, sort.dir)
          const t = totals(groups)
          return (
            <>
              <section aria-label="Totals" className="grid grid-cols-2 gap-px overflow-hidden rounded-3xl border bg-border sm:grid-cols-4">
                <Total label="Apps" value={String(groups.length)} />
                <Total label="Processes" value={String(t.procs)} />
                <Total label="CPU in use" value={`${Math.round(live.snap?.cpu ?? t.cpu)}%`} />
                <Total label="Memory in use" value={bytes(t.memBytes)} />
              </section>
              <Panel
                title="Running apps"
                action={
                  <span className="flex items-center gap-2">
                    <SampleMark res={procs.res} />
                    <Button variant="outline" size="sm" className="rounded-full" onClick={openWindowsTaskManager}>
                      <ArrowSquareOut /> Windows Task Manager
                    </Button>
                  </span>
                }
                flush
              >
                <div className="flex flex-wrap items-center gap-3 border-b px-4 py-3">
                  <SearchField value={q} onValueChange={setQ} placeholder="Search apps and processes" className="max-w-80" />
                  {note && (
                    <span className="flex items-center gap-3 text-sm text-muted-foreground" role="status">
                      {note.text}
                      {note.retry && (
                        <Button size="sm" className="rounded-full" onClick={() => (act(note.retry!.t, note.retry!.a, true), setNote(null))}>
                          Do it as admin
                        </Button>
                      )}
                    </span>
                  )}
                </div>
                <div className="overflow-x-auto">
                  <ProcTable groups={shown} sort={sort} onSort={onSort} cores={cores} onAction={act} />
                </div>
              </Panel>
            </>
          )
        }}
      </Resolved>
      <StartupPanel />
      <ServicesPanel />
      <TasksPanel />
      <AppsPanel />

      <AlertDialog open={!!ending} onOpenChange={(v) => !v && setEnding(null)}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>End {ending?.label}?</AlertDialogTitle>
            <AlertDialogDescription>Anything not saved in it is lost.</AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel className="rounded-full">Keep it running</AlertDialogCancel>
            <AlertDialogAction variant="destructive" className="rounded-full" onClick={() => ending && act(ending, { action: "end" })}>
              End task
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </div>
  )
}

function Total({ label, value }: { label: string; value: string }) {
  return (
    <div className="flex flex-col gap-1 bg-card px-5 py-4">
      <span className="text-xs text-muted-foreground">{label}</span>
      <span className="tabular text-2xl font-semibold tracking-tight">{value}</span>
    </div>
  )
}
