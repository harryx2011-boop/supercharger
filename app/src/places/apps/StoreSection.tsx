import { useEffect, useRef, useState } from "react"
import { Checkbox } from "@/components/ui/checkbox"
import { hasData, useCall } from "@/lib/api/call"
import { APP_TAG, filterApps, removeApps, removeAsk, restoreApps, safeIds, said, sampleApps, sampleRemoved, UNDO_MS, type AppTag, type Removed, type StoreApp } from "@/features/taskmgr/apps"
import { cn } from "@/lib/utils"
import { Button } from "@/ui/Button"
import { Notice } from "@/ui/Notice"
import { RiskFilter } from "@/ui/RiskFilter"
import { Row } from "@/ui/Row"
import { SearchField } from "@/ui/SearchField"
import { Section } from "@/ui/Section"
import { Confirm } from "./Confirm"
import { KeptList, useKept } from "./kept"
import { StatusLine } from "./StatusLine"

const TAGS = [{ id: "all", label: "All" }, ...(Object.keys(APP_TAG) as AppTag[]).map((t) => ({ id: t, label: APP_TAG[t] }))]
const TONE = { safe: "text-status-ok", caution: "text-status-warn", leave_on: "text-muted-foreground" } as const

/** Store apps that came with Windows: tagged Safe, Caution or Leave on, removed for this account only, with Undo for 8 s and a Recently removed list. */
export function StoreSection() {
  const list = useCall<StoreApp[]>("apps_list", {}, sampleApps)
  const removed = useCall<Removed[]>("apps_removed", {}, sampleRemoved)
  const kept = useKept(list.res)
  const [q, setQ] = useState("")
  const [tag, setTag] = useState("all")
  const [picked, setPicked] = useState<Set<string>>(() => new Set())
  const [asking, setAsking] = useState<StoreApp[] | null>(null)
  const [busy, setBusy] = useState(false)
  const [note, setNote] = useState<{ text: string; undo?: string[] } | null>(null)
  const timer = useRef<number | undefined>(undefined)
  const all = hasData(list.res) ? list.res.data : (kept.data ?? [])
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
    list.reload()
    removed.reload()
  }

  async function restore(ids: string[]) {
    setBusy(true)
    const r = await restoreApps(ids)
    setBusy(false)
    setNote({ text: said(r, "Put back") })
    list.reload()
    removed.reload()
  }

  const gone = hasData(removed.res) ? removed.res.data : []
  return (
    <div className="flex flex-col gap-10">
      <div className="flex flex-col">
        <div className="flex flex-wrap items-center gap-3 py-4">
          <SearchField value={q} onChange={setQ} placeholder="Search apps" aria-label="Search Store apps" />
          <RiskFilter label="Tag" options={TAGS} value={tag} onChange={setTag} />
          <span className="ml-auto flex items-center gap-2">
            <Button disabled={!all.length || busy} onClick={() => setPicked(new Set(safeIds(all)))}>
              Tick safe apps
            </Button>
            <Button disabled={!chosen.length || busy} onClick={() => setAsking(chosen)}>
              Remove{chosen.length ? ` ${chosen.length}` : ""}
            </Button>
          </span>
        </div>
        {note && (
          <StatusLine
            key={note.undo?.join() ?? note.text}
            text={note.text}
            action={note.undo ? { label: "Undo", onClick: () => restore(note.undo!), disabled: busy } : undefined}
            expires={note.undo ? { ms: UNDO_MS, onExpire: () => setNote((n) => n && { text: n.text }) } : undefined}
          />
        )}
        <KeptList kept={kept} what="Store apps" onRetry={list.reload} skeletonRows={8}>
          {(apps) => {
            const shown = filterApps(apps, q, tag === "all" ? null : (tag as AppTag))
            return shown.length ? (
              shown.map((a) => (
                <Row
                  key={a.fullName}
                  title={
                    <label className="flex min-w-0 items-center gap-3">
                      <Checkbox checked={picked.has(a.fullName)} disabled={busy} onCheckedChange={(v) => toggle(a.fullName, v === true)} aria-label={`Pick ${a.display}`} />
                      <span className="truncate" title={a.display}>{a.display}</span>
                    </label>
                  }
                  sentence={<span className="block truncate pl-7">{a.why ?? [a.publisher, a.version].filter(Boolean).join(", ")}</span>}
                  control={a.tag ? <span className={cn("text-14 font-medium", TONE[a.tag])}>{APP_TAG[a.tag]}</span> : undefined}
                />
              ))
            ) : (
              <Notice kind="empty" message="No app matches." action={{ label: "Clear search", onClick: () => (setQ(""), setTag("all")) }} />
            )
          }}
        </KeptList>
      </div>
      {gone.length > 0 && (
        <Section title="Recently removed">
          {gone.map((r) => (
            <Row
              key={r.fullName}
              title={r.display}
              sentence={`Removed ${new Date(r.at * 1000).toLocaleDateString()}`}
              control={
                <Button disabled={busy} onClick={() => restore([r.fullName])}>
                  Put back
                </Button>
              }
            />
          ))}
        </Section>
      )}
      <Confirm ask={asking && removeAsk(asking)} onCancel={() => setAsking(null)} onConfirm={() => asking && remove(asking)} />
    </div>
  )
}
