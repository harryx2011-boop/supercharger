// Services section of the Task Manager tab (plan 2026-11-09-v0.3, goal 13): every service with
// its tag, stop / start and startup type, each change shown first, plus the bloat batch.
import { useState } from "react"
import { ArrowCounterClockwise, ListChecks } from "@phosphor-icons/react"
import { ConfirmDialog } from "@/components/confirm-dialog"
import { Focusable } from "@/components/focusable"
import { Resolved, SampleMark } from "@/components/res-state"
import { Button } from "@/components/ui/button"
import { FilterPill, FilterPillGroup } from "@/components/ui/filter-pill"
import { Panel } from "@/components/ui/panel"
import { SearchField } from "@/components/ui/search-field"
import { hasData, useCall, type Res } from "@/lib/api/call"
import { failText } from "@/lib/api/reply"
import { BloatDialog } from "./BloatDialog"
import { applyBloat, filterServices, sampleBloat, sampleServices, serviceAsk, setService, TAG, undoServices, type Bloat, type Change, type Reply, type Service, type Tag } from "./services"
import { ServicesTable } from "./ServicesTable"

const TAGS = Object.keys(TAG) as Tag[]

function said(r: Res<Reply>, done: string) {
  if (r.kind === "unbuilt") return "Changing services is not available yet."
  if (r.kind === "error") return failText(r.message, "Windows refused the change.")
  if (r.data.ok) return r.data.message ?? done
  if (r.data.needsAdmin && !r.data.message) return "Windows needs admin rights for this change."
  return failText(r.data.message, "Windows refused the change.")
}

export function ServicesPanel() {
  const list = useCall<Service[]>("services_list", {}, sampleServices)
  const bloat = useCall<Bloat[]>("services_bloat", {}, sampleBloat)
  const [q, setQ] = useState("")
  const [tag, setTag] = useState<Tag | null>(null)
  const [asking, setAsking] = useState<{ s: Service; c: Change } | null>(null)
  const [batchOpen, setBatchOpen] = useState(false)
  const [busy, setBusy] = useState<string | null>(null)
  const [note, setNote] = useState<{ text: string; batchId?: string } | null>(null)

  async function change(s: Service, c: Change) {
    setAsking(null)
    setBusy(s.name)
    const r = await setService(s.name, c)
    setBusy(null)
    setNote({ text: said(r, `${s.display} is changed.`), batchId: hasData(r) ? r.data.batchId : undefined })
    list.reload()
  }

  async function batch(changes: { name: string; startType: Service["startType"] }[]) {
    setBatchOpen(false)
    const r = await applyBloat(changes)
    setNote({ text: said(r, `${changes.length} service${changes.length === 1 ? "" : "s"} changed.`), batchId: hasData(r) ? r.data.batchId : undefined })
    list.reload()
    bloat.reload()
  }

  async function undo(batchId: string) {
    const r = await undoServices(batchId)
    setNote({ text: said(r, "Put back the way it was.") })
    list.reload()
    bloat.reload()
  }

  return (
    <Focusable id="services">
      <Panel
        title="Services"
        description="Everything Windows runs in the background, tagged by how safe it is to turn off."
        action={
          <span className="flex items-center gap-2">
            <SampleMark res={list.res} />
            <Button size="sm" className="rounded-full" disabled={!hasData(bloat.res)} onClick={() => setBatchOpen(true)}>
              <ListChecks /> Review the bloat list
            </Button>
          </span>
        }
        flush
      >
        <div className="flex flex-wrap items-center gap-3 border-b px-4 py-3">
          <SearchField value={q} onValueChange={setQ} placeholder="Search services" className="max-w-72" />
          <FilterPillGroup aria-label="Tag">
            {TAGS.map((t) => (
              <FilterPill key={t} pressed={tag === t} onPressedChange={(on) => setTag(on ? t : null)}>
                {TAG[t]}
              </FilterPill>
            ))}
          </FilterPillGroup>
        </div>
        {note && (
          <div className="flex flex-wrap items-center gap-3 border-b px-4 py-3 text-sm" role="status">
            <span className="text-muted-foreground">{note.text}</span>
            {note.batchId && (
              <Button variant="outline" size="sm" className="ml-auto rounded-full" onClick={() => undo(note.batchId!)}>
                <ArrowCounterClockwise /> Undo
              </Button>
            )}
          </div>
        )}
        <Resolved res={list.res} what="Windows services" compact>
          {(all) => {
            const shown = filterServices(all, q, tag)
            return shown.length ? (
              <div className="max-h-[32rem] overflow-auto">
                <ServicesTable services={shown} busy={busy} onChange={(s, c) => setAsking({ s, c })} />
              </div>
            ) : (
              <p className="px-5 py-6 text-sm text-muted-foreground">No service matches.</p>
            )
          }}
        </Resolved>
      </Panel>
      <ConfirmDialog ask={asking && serviceAsk(asking.s, asking.c)} onCancel={() => setAsking(null)} onConfirm={() => asking && change(asking.s, asking.c)} />
      {hasData(bloat.res) && <BloatDialog open={batchOpen} onOpenChange={setBatchOpen} bloat={bloat.res.data} onApply={batch} />}
    </Focusable>
  )
}
