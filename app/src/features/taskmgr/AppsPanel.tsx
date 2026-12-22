// Store apps section of the Task Manager tab (v0.4, from optimizerDuck's Bloatware page): removable
// Store apps tagged Safe / Caution / Leave on, removal for this account only, Undo for 8 s, and a
// Recently removed list that puts an app back while Windows still has its files.
import { useEffect, useRef, useState } from "react"
import { ArrowCounterClockwise, Checks, Trash } from "@phosphor-icons/react"
import { ConfirmDialog } from "@/components/confirm-dialog"
import { Focusable } from "@/components/focusable"
import { Resolved, SampleMark } from "@/components/res-state"
import { Button } from "@/components/ui/button"
import { Checkbox } from "@/components/ui/checkbox"
import { FilterPill, FilterPillGroup } from "@/components/ui/filter-pill"
import { ListRow } from "@/components/ui/list-row"
import { Panel } from "@/components/ui/panel"
import { SearchField } from "@/components/ui/search-field"
import { StatusPill } from "@/components/ui/status-pill"
import { hasData, useCall } from "@/lib/api/call"
import { APP_TAG, filterApps, removeApps, removeAsk, restoreApps, safeIds, said, sampleApps, sampleRemoved, UNDO_MS, type AppTag, type Removed, type StoreApp } from "./apps"

const TAGS = Object.keys(APP_TAG) as AppTag[]
const TONE = { safe: "ok", caution: "warn", leave_on: "idle" } as const

export function AppsPanel() {
  const list = useCall<StoreApp[]>("apps_list", {}, sampleApps)
  const removed = useCall<Removed[]>("apps_removed", {}, sampleRemoved)
  const [q, setQ] = useState("")
  const [tag, setTag] = useState<AppTag | null>(null)
  const [picked, setPicked] = useState<Set<string>>(() => new Set())
  const [asking, setAsking] = useState<StoreApp[] | null>(null)
  const [busy, setBusy] = useState(false)
  const [note, setNote] = useState<{ text: string; undo?: string[] } | null>(null)
  const timer = useRef<number | undefined>(undefined)
  const all = hasData(list.res) ? list.res.data : []
  const chosen = all.filter((a) => picked.has(a.fullName))

  useEffect(() => () => window.clearTimeout(timer.current), [])

  function toggle(id: string, on: boolean) {
    setPicked((p) => {
      const n = new Set(p)
      if (on) n.add(id)
      else n.delete(id)
      return n
    })
  }

  async function remove(apps: StoreApp[]) {
    setAsking(null)
    setBusy(true)
    const r = await removeApps(apps.map((a) => a.fullName))
    setBusy(false)
    setPicked(new Set())
    const undo = hasData(r) && r.data.done.length ? r.data.done : undefined
    setNote({ text: said(r, "Removed"), undo })
    window.clearTimeout(timer.current)
    if (undo) timer.current = window.setTimeout(() => setNote((n) => n && { text: n.text }), UNDO_MS)
    list.reload()
    removed.reload()
  }

  async function restore(ids: string[]) {
    window.clearTimeout(timer.current)
    setBusy(true)
    const r = await restoreApps(ids)
    setBusy(false)
    setNote({ text: said(r, "Put back") })
    list.reload()
    removed.reload()
  }

  return (
    <Focusable id="apps">
      <Panel title="Store apps" description="Apps that came with Windows or from the Microsoft Store. Removing one takes it off your account only." action={<SampleMark res={list.res} />} flush>
        <div className="flex flex-wrap items-center gap-3 border-b px-4 py-3">
          <SearchField value={q} onValueChange={setQ} placeholder="Search apps" className="max-w-72" />
          <FilterPillGroup aria-label="Tag">
            {TAGS.map((t) => (
              <FilterPill key={t} pressed={tag === t} onPressedChange={(on) => setTag(on ? t : null)}>
                {APP_TAG[t]}
              </FilterPill>
            ))}
          </FilterPillGroup>
          <span className="ml-auto flex items-center gap-2">
            <Button variant="outline" size="sm" className="rounded-full" disabled={!all.length || busy} onClick={() => setPicked(new Set(safeIds(all)))}>
              <Checks /> Tick safe apps
            </Button>
            <Button variant="destructive" size="sm" className="rounded-full" disabled={!chosen.length || busy} onClick={() => setAsking(chosen)}>
              <Trash /> Remove{chosen.length ? ` ${chosen.length}` : ""}
            </Button>
          </span>
        </div>
        {note && (
          <div className="flex flex-wrap items-center gap-3 border-b px-4 py-3 text-sm" role="status">
            <span className="text-muted-foreground">{note.text}</span>
            {note.undo && (
              <Button variant="outline" size="sm" className="ml-auto rounded-full" disabled={busy} onClick={() => restore(note.undo!)}>
                <ArrowCounterClockwise /> Undo
              </Button>
            )}
          </div>
        )}
        <Resolved res={list.res} what="Store apps" compact>
          {(apps) => {
            const shown = filterApps(apps, q, tag)
            return shown.length ? (
              <div className="max-h-[32rem] divide-y overflow-auto">
                {shown.map((a) => (
                  <ListRow
                    key={a.fullName}
                    media={<Checkbox checked={picked.has(a.fullName)} disabled={busy} onCheckedChange={(v) => toggle(a.fullName, v === true)} aria-label={`Pick ${a.display}`} />}
                    title={a.display}
                    description={a.why ?? [a.publisher, a.version].filter(Boolean).join(" · ")}
                    meta={a.tag ? <StatusPill tone={TONE[a.tag]} live={false}>{APP_TAG[a.tag]}</StatusPill> : undefined}
                  />
                ))}
              </div>
            ) : (
              <p className="px-5 py-6 text-sm text-muted-foreground">No app matches.</p>
            )
          }}
        </Resolved>
        {hasData(removed.res) && removed.res.data.length > 0 && (
          <div className="border-t">
            <p className="px-4 pt-3 text-xs font-medium text-muted-foreground">Recently removed</p>
            <div className="divide-y">
              {removed.res.data.map((r) => (
                <ListRow
                  key={r.fullName}
                  title={r.display}
                  description={`Removed ${new Date(r.at * 1000).toLocaleDateString()}`}
                  actions={
                    <Button variant="outline" size="sm" className="rounded-full" disabled={busy} onClick={() => restore([r.fullName])}>
                      <ArrowCounterClockwise /> Put back
                    </Button>
                  }
                />
              ))}
            </div>
          </div>
        )}
      </Panel>
      <ConfirmDialog ask={asking && removeAsk(asking)} onCancel={() => setAsking(null)} onConfirm={() => asking && remove(asking)} />
    </Focusable>
  )
}
