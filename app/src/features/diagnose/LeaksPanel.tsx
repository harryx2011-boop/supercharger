// Memory leak watch (plan 2026-11-09-v0.3, goal 5): apps whose memory rose steadily for hours,
// each in one sentence with a restart that says what it does first. Leak alerts open a row.
import { useState } from "react"
import { ArrowClockwise } from "@phosphor-icons/react"
import { ConfirmDialog } from "@/components/confirm-dialog"
import { Focusable } from "@/components/focusable"
import { Resolved, SampleMark } from "@/components/res-state"
import { Button } from "@/components/ui/button"
import { ListRow } from "@/components/ui/list-row"
import { Panel } from "@/components/ui/panel"
import { useCall } from "@/lib/api/call"
import { bytes } from "@/lib/format"
import { fixPreview } from "@/features/dashboard/culprits"
import { leakAsCulprit, leakLine, restartLeak, sampleLeaks, type Leak } from "./diag"

export function LeaksPanel() {
  const leaks = useCall<Leak[]>("leaks_list", {}, sampleLeaks, 60_000)
  const [asking, setAsking] = useState<Leak | null>(null)
  const [note, setNote] = useState<{ text: string; l: Leak; retry?: number[] } | null>(null)

  async function restart(l: Leak, retry?: number[]) {
    setAsking(null)
    setNote(null)
    const o = await restartLeak(l, retry)
    setNote(o.text ? { text: o.text, l, retry: o.retry } : null)
    leaks.reload()
  }

  return (
    <Panel title="Memory leaks" description="Apps whose memory kept rising for two hours or more without coming back down." action={<SampleMark res={leaks.res} />} flush>
      <Resolved res={leaks.res} what="memory leaks" compact>
        {(list) =>
          list.length === 0 ? (
            <p className="px-5 py-6 text-sm text-muted-foreground">No app is leaking memory.</p>
          ) : (
            <div className="divide-y">
              {list.map((l) => (
                <Focusable key={l.pid} id={`leak:${l.name}`} className="rounded-none">
                  <ListRow
                    className="px-5"
                    title={leakLine(l)}
                    description={`${bytes(l.privateBytes)} now · about ${Math.round(l.mbPerH)} MB more every hour`}
                    actions={
                      <Button variant="outline" size="sm" className="rounded-full" onClick={() => setAsking(l)}>
                        <ArrowClockwise /> Restart it
                      </Button>
                    }
                  />
                </Focusable>
              ))}
            </div>
          )
        }
      </Resolved>
      {note && (
        <div className="flex flex-wrap items-center gap-3 border-t px-5 py-3 text-sm" role="status">
          <span className="text-muted-foreground">{note.text}</span>
          {note.retry && (
            <Button size="sm" className="ml-auto rounded-full" onClick={() => restart(note.l, note.retry)}>
              Do it as admin
            </Button>
          )}
        </div>
      )}
      <ConfirmDialog ask={asking && fixPreview(leakAsCulprit(asking))} onCancel={() => setAsking(null)} onConfirm={() => asking && restart(asking)} />
    </Panel>
  )
}
