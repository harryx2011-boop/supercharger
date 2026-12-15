import { useState } from "react"
import { useCall } from "@/lib/api/call"
import { sampleBoots, sampleStartup, startupToggle, type Boot, type Startup } from "@/features/taskmgr/procs"
import { Row } from "@/ui/Row"
import { Section } from "@/ui/Section"
import { Switch } from "@/ui/Switch"
import { BootTimes } from "./BootTimes"
import { KeptList, useKept } from "./kept"
import { StatusLine } from "./StatusLine"

/** Apps that start when you sign in. A change that needs admin rights asks first, then runs through the Windows prompt. */
export function StartupSection() {
  const list = useCall<Startup[]>("startup_list", {}, sampleStartup)
  const boots = useCall<Boot[]>("boot_times", {}, sampleBoots)
  const kept = useKept(list.res)
  const bootKept = useKept(boots.res)
  const [note, setNote] = useState<{ text: string; retry?: () => void } | null>(null)
  const [busy, setBusy] = useState<string | null>(null)

  async function flip(s: Startup, enabled: boolean, elevated = false) {
    setBusy(s.id)
    const r = await startupToggle({ id: s.id, enabled, elevated })
    setBusy(null)
    if (r.kind === "unbuilt") return setNote({ text: "Changing startup apps is not available yet." })
    if (r.kind === "error") return setNote({ text: r.message })
    if (r.data.needsAdmin && !elevated) return setNote({ text: `${s.name} starts for all users, so Windows will ask for permission.`, retry: () => flip(s, enabled, true) })
    setNote(r.data.ok ? (r.data.message ? { text: r.data.message } : null) : { text: r.data.message ?? "Windows refused the change." })
    list.reload()
  }

  return (
    <div className="flex flex-col gap-10 pt-2">
      <div>
        {note && <StatusLine text={note.text} action={note.retry ? { label: "Change as admin", onClick: () => (note.retry!(), setNote(null)) } : undefined} />}
        <KeptList kept={kept} what="startup apps" onRetry={list.reload}>
          {(items) =>
            items.map((s) => (
              <Row
                key={s.id}
                title={s.name}
                sentence={[s.publisher, s.location, s.needsAdmin ? "Needs admin" : null].filter(Boolean).join(", ")}
                disabled={!s.enabled}
                pending={busy === s.id}
                control={
                  <>
                    <span className="w-8 text-right text-14 text-muted-foreground">{s.enabled ? "On" : "Off"}</span>
                    <Switch checked={s.enabled} disabled={busy === s.id} onCheckedChange={(v) => flip(s, v)} label={`Start ${s.name} at sign-in`} />
                  </>
                }
              />
            ))
          }
        </KeptList>
      </div>
      <Section title="Boot time">
        <KeptList kept={bootKept} what="boot times" onRetry={boots.reload} skeletonRows={2}>
          {(b) => <BootTimes boots={b.slice(-5)} />}
        </KeptList>
      </Section>
    </div>
  )
}
