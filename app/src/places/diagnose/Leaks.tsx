// Memory leak watch: apps whose memory rose steadily for hours, each in one sentence with a restart
// that says what it does first. Leak alerts open a row.
import { useState } from "react"
import { Focusable } from "@/components/focusable"
import { useCall } from "@/lib/api/call"
import { bytes } from "@/lib/format"
import { fixPreview } from "@/features/dashboard/culprits"
import { leakAsCulprit, leakLine, restartLeak, sampleLeaks, type Leak } from "@/features/diagnose/diag"
import { Button } from "@/ui/Button"
import { Notice } from "@/ui/Notice"
import { Row } from "@/ui/Row"
import { Section } from "@/ui/Section"
import { ConfirmAsk } from "../safety/Confirm"
import { Loaded } from "../safety/Loaded"

export function LeakRows({ list, onRestart }: { list: Leak[]; onRestart: (l: Leak) => void }) {
  if (list.length === 0) return <Notice kind="empty" message="No app is leaking memory." />
  return (
    <ol>
      {list.map((l) => (
        <li key={l.pid}>
          <Focusable id={`leak:${l.name}`} className="rounded-none">
            <Row
              title={<span className="[overflow-wrap:anywhere]">{leakLine(l)}</span>}
              sentence={`${bytes(l.privateBytes)} now · about ${Math.round(l.mbPerH)} MB more every hour`}
              control={<Button onClick={() => onRestart(l)}>Restart it</Button>}
            />
          </Focusable>
        </li>
      ))}
    </ol>
  )
}

export function Leaks() {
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
    <Section title="Memory leaks">
      <Loaded res={leaks.res} what="your memory leaks" reload={leaks.reload} rows={2}>
        {(list) => <LeakRows list={list} onRestart={setAsking} />}
      </Loaded>
      {note && <Notice kind="empty" message={note.text} action={note.retry ? { label: "Do it as admin", onClick: () => void restart(note.l, note.retry) } : undefined} />}
      <ConfirmAsk ask={asking && fixPreview(leakAsCulprit(asking))} onCancel={() => setAsking(null)} onConfirm={() => asking && void restart(asking)} />
    </Section>
  )
}
