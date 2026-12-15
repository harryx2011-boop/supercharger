// Slow boot: the last boot and its trend over recent starts, then the startup apps and services that
// cost the most seconds, each with one fix.
import { useState } from "react"
import { Focusable } from "@/components/focusable"
import { useCall } from "@/lib/api/call"
import { bootFixPreview, bootSaid, bootTrend, disableAtBoot, sampleBoot, type BootExplain, type BootItem } from "@/features/diagnose/diag"
import { Button } from "@/ui/Button"
import { Notice } from "@/ui/Notice"
import { Row } from "@/ui/Row"
import { Section } from "@/ui/Section"
import { ConfirmAsk } from "../safety/Confirm"
import { Loaded } from "../safety/Loaded"
import { BootBars } from "./BootBars"

export function BootRows({ data, onTurnOff }: { data: BootExplain; onTurnOff: (i: BootItem) => void }) {
  const boots = data.boots.slice(-20)
  const last = boots[boots.length - 1]
  return (
    <>
      <Row title={last ? `${(last.ms / 1000).toFixed(0)} s last boot` : "No boots recorded yet."} sentence={bootTrend(data.trend)} />
      {last && (
        <div className="border-b border-border px-3 py-4">
          <BootBars boots={boots} />
        </div>
      )}
      {[...data.items]
        .sort((x, y) => y.ms - x.ms)
        .map((i) => (
          <Row
            key={`${i.kind}-${i.name}`}
            title={<span className="block truncate">{i.name}</span>}
            sentence={`${i.kind} · slow at ${i.boots} of these boots`}
            columns={[{ width: 72, children: <span className="font-mono tabular text-14">+{(i.ms / 1000).toFixed(1)} s</span> }]}
            control={<div className="flex w-24 justify-end">{i.fix && <Button onClick={() => onTurnOff(i)}>Turn off</Button>}</div>}
          />
        ))}
    </>
  )
}

export function Boot() {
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
    <Focusable id="boot" className="rounded-lg">
      <Section title="Slow boot">
        <Loaded res={boot.res} what="your boot times" reload={boot.reload} rows={4}>
          {(b) => <BootRows data={b} onTurnOff={setAsking} />}
        </Loaded>
        {note && <Notice kind="empty" message={note.text} action={note.asAdmin ? { label: "Do it as admin", onClick: () => void turnOff(note.i, true) } : undefined} />}
      </Section>
      <ConfirmAsk ask={asking && bootFixPreview(asking)} onCancel={() => setAsking(null)} onConfirm={() => asking && void turnOff(asking)} />
    </Focusable>
  )
}
