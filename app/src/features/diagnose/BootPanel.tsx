// Slow boot explainer (plan 2026-11-09-v0.3, goal 3): the boot total and its trend over recent
// boots, then the startup apps and services that cost the most seconds, each with one fix.
import { useState } from "react"
import { Power } from "@phosphor-icons/react"
import { ConfirmDialog } from "@/components/confirm-dialog"
import { Focusable } from "@/components/focusable"
import { Resolved, SampleMark } from "@/components/res-state"
import { Button } from "@/components/ui/button"
import { ListRow } from "@/components/ui/list-row"
import { Panel } from "@/components/ui/panel"
import { useCall } from "@/lib/api/call"
import { BootBars } from "@/features/taskmgr/StartupPanel"
import { bootFixPreview, bootSaid, bootTrend, disableAtBoot, sampleBoot, type BootExplain, type BootItem } from "./diag"

export function BootPanel() {
  const boot = useCall<BootExplain>("boot_explain", {}, sampleBoot)
  const [asking, setAsking] = useState<BootItem | null>(null)
  const [note, setNote] = useState<{ text: string; i: BootItem; asAdmin?: true } | null>(null)

  async function turnOff(i: BootItem, elevated = false) {
    setAsking(null)
    setNote(null)
    const said = bootSaid(i, await disableAtBoot(i, elevated), elevated)
    setNote({ ...said, i })
    boot.reload()
  }

  return (
    <Focusable id="boot">
      <Panel title="Slow boot" description="What Windows waited for at recent starts." action={<SampleMark res={boot.res} />}>
        <Resolved res={boot.res} what="boot times" compact>
          {(b) => (
            <div className="flex flex-col gap-5">
              <BootBars boots={b.boots.slice(-20)} />
              <p className="text-sm text-muted-foreground">{bootTrend(b.trend)}</p>
              {b.items.length > 0 && (
                <div className="-mx-6 divide-y border-t">
                  {[...b.items]
                    .sort((x, y) => y.ms - x.ms)
                    .map((i) => (
                      <ListRow
                        key={`${i.kind}-${i.name}`}
                        className="px-6"
                        title={i.name}
                        description={`${i.kind} · slow at ${i.boots} of these boots`}
                        meta={`+${(i.ms / 1000).toFixed(1)} s`}
                        actions={
                          i.fix && (
                            <Button variant="outline" size="sm" className="rounded-full" onClick={() => setAsking(i)}>
                              <Power /> Turn off
                            </Button>
                          )
                        }
                      />
                    ))}
                </div>
              )}
              {note && (
                <div className="flex flex-wrap items-center gap-3 text-sm" role="status">
                  <span className="text-muted-foreground">{note.text}</span>
                  {note.asAdmin && (
                    <Button size="sm" className="ml-auto rounded-full" onClick={() => turnOff(note.i, true)}>
                      Do it as admin
                    </Button>
                  )}
                </div>
              )}
            </div>
          )}
        </Resolved>
      </Panel>
      <ConfirmDialog ask={asking && bootFixPreview(asking)} onCancel={() => setAsking(null)} onConfirm={() => asking && turnOff(asking)} />
    </Focusable>
  )
}
