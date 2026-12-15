import { useState } from "react"
import { useCall } from "@/lib/api/call"
import { sampleSafety, setAutostart, splitSafety, undoAsk, undoEntry, undoSaid, type Entry } from "@/features/safety/safety"
import { Notice } from "@/ui/Notice"
import { Section } from "@/ui/Section"
import type { PlaceProps } from "../registry"
import { AutostartRow } from "./AutostartRow"
import { ChangeRows } from "./ChangeRows"
import { ConfirmAsk } from "./Confirm"
import { Loaded } from "./Loaded"
import { PointRows } from "./PointRows"

/** Safety: every change with Undo, the restore points, and Start with Windows. The tweak history is the History tab of Optimize, not here. */
export default function Place(_: PlaceProps) {
  const list = useCall<Entry[]>("safety_list", {}, sampleSafety, 30_000)
  const auto = useCall<{ on: boolean }>("autostart_get", {}, () => ({ on: true }))
  const [asking, setAsking] = useState<Entry | null>(null)
  const [busy, setBusy] = useState<string | null>(null)
  const [flipping, setFlipping] = useState(false)
  const [note, setNote] = useState<string | null>(null)

  async function undo(e: Entry) {
    setAsking(null)
    setBusy(e.id)
    const r = await undoEntry(e.id)
    setBusy(null)
    setNote(undoSaid(e, r))
    list.reload()
  }

  async function flip(on: boolean) {
    setFlipping(true)
    const r = await setAutostart(on)
    setFlipping(false)
    setNote(r.kind === "unbuilt" ? "Start with Windows is not available yet." : r.kind === "error" ? r.message : null)
    auto.reload()
    list.reload()
  }

  return (
    <div className="flex flex-col gap-10 px-(--gutter) pt-2 pb-8">
      <Section title="Changes">
        <Loaded res={list.res} what="your changes" reload={list.reload} rows={4}>
          {(all) => <ChangeRows entries={splitSafety(all).changes} busy={busy} onUndo={setAsking} />}
        </Loaded>
        {note && <Notice kind="empty" message={note} />}
      </Section>
      <Section title="Restore points">
        <Loaded res={list.res} what="your restore points" reload={list.reload} rows={2}>
          {(all) => <PointRows points={splitSafety(all).points} />}
        </Loaded>
      </Section>
      <Section title="Start with Windows">
        <Loaded res={auto.res} what="this setting" reload={auto.reload} rows={1}>
          {(a) => <AutostartRow on={a.on} busy={flipping} onChange={flip} />}
        </Loaded>
      </Section>
      <ConfirmAsk ask={asking && undoAsk(asking)} onCancel={() => setAsking(null)} onConfirm={() => asking && undo(asking)} />
    </div>
  )
}
