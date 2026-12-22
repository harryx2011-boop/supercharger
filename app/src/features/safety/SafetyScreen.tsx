// Safety tab (plan 2026-11-09-v0.3, goal 9): one list of every change Supercharger has made,
// newest first, each with Undo; the restore points it created; and Start with Windows.
import { useState } from "react"
import { ClockCounterClockwise } from "@phosphor-icons/react"
import { ConfirmDialog } from "@/components/confirm-dialog"
import { Resolved, SampleMark } from "@/components/res-state"
import { Panel } from "@/components/ui/panel"
import { Switch } from "@/components/ui/switch"
import { useCall } from "@/lib/api/call"
import { sampleSafety, setAutostart, splitSafety, undoAsk, undoEntry, undoSaid, type Entry } from "./safety"
import { SafetyList, when } from "./SafetyList"

export function SafetyScreen() {
  const list = useCall<Entry[]>("safety_list", {}, sampleSafety, 30_000)
  const auto = useCall<{ on: boolean }>("autostart_get", {}, () => ({ on: true }))
  const [asking, setAsking] = useState<Entry | null>(null)
  const [busy, setBusy] = useState<string | null>(null)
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
    const r = await setAutostart(on)
    setNote(r.kind === "unbuilt" ? "Start with Windows is not available yet." : r.kind === "error" ? r.message : null)
    auto.reload()
    list.reload()
  }

  return (
    <div className="grid items-start gap-6 xl:grid-cols-[2fr_1fr]">
      <Panel title="Every change Supercharger made" description="Newest first. Undo puts each one back the way it was." action={<SampleMark res={list.res} />} flush>
        <Resolved res={list.res} what="the change history" compact>
          {(all) => <SafetyList entries={splitSafety(all).changes} busy={busy} onUndo={setAsking} />}
        </Resolved>
        {note && <p className="border-t px-6 py-3 text-sm text-muted-foreground" role="status">{note}</p>}
      </Panel>

      <div className="flex flex-col gap-6">
        <Panel title="Start with Windows" description="Supercharger starts in the tray when you sign in, so alerts and profiles keep working.">
          <Resolved res={auto.res} what="this setting" compact>
            {(a) => (
              <label className="flex items-center justify-between gap-3 text-sm">
                {a.on ? "On" : "Off"}
                <Switch checked={a.on} onCheckedChange={flip} aria-label="Start with Windows" />
              </label>
            )}
          </Resolved>
        </Panel>
        <Panel title="Restore points" description="Windows restore points Supercharger made before bigger changes." flush>
          <Resolved res={list.res} what="restore points" compact>
            {(all) => <Points points={splitSafety(all).points} />}
          </Resolved>
        </Panel>
      </div>

      <ConfirmDialog ask={asking && undoAsk(asking)} onCancel={() => setAsking(null)} onConfirm={() => asking && undo(asking)} />
    </div>
  )
}

function Points({ points }: { points: Entry[] }) {
  if (!points.length) return <p className="px-5 py-6 text-sm text-muted-foreground">None yet.</p>
  return (
    <ol className="divide-y">
      {points.map((p) => (
        <li key={p.id} className="flex items-center gap-3 px-5 py-3 text-sm">
          <ClockCounterClockwise className="size-4 shrink-0 text-muted-foreground" />
          <span className="min-w-0 flex-1 truncate">{p.title}</span>
          <span className="tabular shrink-0 text-xs text-muted-foreground">{when(p.t)}</span>
        </li>
      ))}
    </ol>
  )
}
