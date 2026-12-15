import { useState } from "react"
import { useCall } from "@/lib/api/call"
import { fixPreview, runFix, sampleCulprits, type Culprit } from "@/features/dashboard/culprits"
import { Notice } from "@/ui/Notice"
import { Section } from "@/ui/Section"
import { Confirm } from "../apps/Confirm"
import { KeptList, useKept } from "../apps/kept"
import { StatusLine } from "../apps/StatusLine"
import { CulpritRows } from "./CulpritRows"

/** The apps working the PC hardest, worst first, each with its reason in words and one fix that says what it does. Re-read every 2 s. */
export function CulpritsSection() {
  const list = useCall<Culprit[]>("culprits", {}, sampleCulprits, 2000)
  const kept = useKept(list.res)
  const [asking, setAsking] = useState<Culprit | null>(null)
  const [note, setNote] = useState<{ text: string; c?: Culprit; retry?: number[] } | null>(null)

  async function fix(c: Culprit, retry?: number[]) {
    setAsking(null)
    setNote(null)
    const o = await runFix(c, retry)
    setNote(o.text ? { text: o.text, c, retry: o.retry } : null)
    list.reload()
  }

  return (
    <Section title="Hardest-working apps">
      {note && <StatusLine text={note.text} action={note.retry && note.c ? { label: "Do it as admin", onClick: () => fix(note.c!, note.retry) } : undefined} />}
      <KeptList kept={kept} what="the apps slowing your PC" onRetry={list.reload}>
        {(rows) => (rows.length === 0 ? <Notice kind="empty" message="Nothing is working your PC hard right now." /> : <CulpritRows rows={rows} onFix={(c) => (fixPreview(c) ? setAsking(c) : fix(c))} />)}
      </KeptList>
      <Confirm ask={asking && fixPreview(asking)} onCancel={() => setAsking(null)} onConfirm={() => asking && fix(asking)} />
    </Section>
  )
}
