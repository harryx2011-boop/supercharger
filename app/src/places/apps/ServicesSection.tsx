import { useState } from "react"
import { hasData, useCall, type Res } from "@/lib/api/call"
import { failText } from "@/lib/api/reply"
import { applyBloat, filterServices, sampleBloat, sampleServices, serviceAsk, setService, TAG, undoServices, type Bloat, type Change, type Reply, type Service, type Tag } from "@/features/taskmgr/services"
import { Button } from "@/ui/Button"
import { Notice } from "@/ui/Notice"
import { RiskFilter } from "@/ui/RiskFilter"
import { SearchField } from "@/ui/SearchField"
import { BloatDialog } from "./BloatDialog"
import { Confirm } from "./Confirm"
import { KeptList, useKept } from "./kept"
import { ServiceRows } from "./ServiceRows"
import { StatusLine } from "./StatusLine"
import { UNDO_MS } from "@/features/taskmgr/tasks"

const TAGS = [{ id: "all", label: "All" }, ...(Object.keys(TAG) as Tag[]).map((t) => ({ id: t, label: TAG[t] }))]

function said(r: Res<Reply>, done: string) {
  if (r.kind === "unbuilt") return "Changing services is not available yet."
  if (r.kind === "error") return failText(r.message, "Windows refused the change.")
  if (r.data.ok) return r.data.message ?? done
  if (r.data.needsAdmin && !r.data.message) return "Windows needs admin rights for this change."
  return failText(r.data.message, "Windows refused the change.")
}

/** Every Windows service with its tag, Stop or Start and startup type; each change is shown first and can be undone for 8 s. */
export function ServicesSection() {
  const list = useCall<Service[]>("services_list", {}, sampleServices)
  const bloat = useCall<Bloat[]>("services_bloat", {}, sampleBloat)
  const kept = useKept(list.res)
  const [q, setQ] = useState("")
  const [tag, setTag] = useState("all")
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

  const ask = asking && serviceAsk(asking.s, asking.c)
  return (
    <div className="flex flex-col">
      <div className="flex flex-wrap items-center gap-3 py-4">
        <SearchField value={q} onChange={setQ} placeholder="Search services" aria-label="Search services" />
        <RiskFilter label="Tag" options={TAGS} value={tag} onChange={setTag} />
        <Button variant="action" className="ml-auto" disabled={!hasData(bloat.res)} onClick={() => setBatchOpen(true)}>
          Review the bloat list
        </Button>
      </div>
      {note && (
        <StatusLine
          key={note.batchId ?? note.text}
          text={note.text}
          action={note.batchId ? { label: "Undo", onClick: () => undo(note.batchId!) } : undefined}
          expires={note.batchId ? { ms: UNDO_MS, onExpire: () => setNote((n) => (n?.batchId ? { text: n.text } : n)) } : undefined}
        />
      )}
      <KeptList kept={kept} what="Windows services" onRetry={list.reload} skeletonRows={8}>
        {(all) => {
          const shown = filterServices(all, q, tag === "all" ? null : (tag as Tag))
          return shown.length ? (
            <ServiceRows services={shown} busy={busy} onChange={(s, c) => setAsking({ s, c })} />
          ) : (
            <Notice kind="empty" message="No service matches." action={{ label: "Clear search", onClick: () => (setQ(""), setTag("all")) }} />
          )
        }}
      </KeptList>
      <Confirm ask={ask} onCancel={() => setAsking(null)} onConfirm={() => asking && change(asking.s, asking.c)} />
      {hasData(bloat.res) && <BloatDialog open={batchOpen} onOpenChange={setBatchOpen} bloat={bloat.res.data} onApply={batch} />}
    </div>
  )
}
