// Startup apps (plan Q79) with the last boot times beside them, so turning one off shows up as
// a faster boot next time. A change that needs admin rights asks first, then runs through UAC.
import { useState } from "react"
import { ShieldCheck } from "@phosphor-icons/react"
import { Resolved, SampleMark } from "@/components/res-state"
import { Button } from "@/components/ui/button"
import { ListRow } from "@/components/ui/list-row"
import { Panel } from "@/components/ui/panel"
import { Switch } from "@/components/ui/switch"
import { useCall } from "@/lib/api/call"
import { sampleBoots, sampleStartup, startupToggle, type Boot, type Startup } from "./procs"

export function StartupPanel() {
  const list = useCall<Startup[]>("startup_list", {}, sampleStartup)
  const boots = useCall<Boot[]>("boot_times", {}, sampleBoots)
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
    <div className="grid gap-4 lg:grid-cols-[2fr_1fr]">
      <Panel title="Startup apps" description="Apps that start when you sign in." action={<SampleMark res={list.res} />} flush>
        <Resolved res={list.res} what="startup apps" compact>
          {(items) => (
            <div className="divide-y">
              {items.map((s) => (
                <ListRow
                  key={s.id}
                  title={s.name}
                  description={`${s.publisher ? `${s.publisher} · ` : ""}${s.location}`}
                  meta={s.needsAdmin ? <ShieldCheck aria-label="Needs admin" className="size-4" /> : undefined}
                  actions={<Switch checked={s.enabled} disabled={busy === s.id} onCheckedChange={(v) => flip(s, v)} aria-label={`Start ${s.name} at sign-in`} />}
                />
              ))}
            </div>
          )}
        </Resolved>
        {note && (
          <div className="flex flex-wrap items-center gap-3 border-t px-5 py-3 text-sm">
            <span className="text-muted-foreground">{note.text}</span>
            {note.retry && (
              <Button size="sm" className="ml-auto rounded-full" onClick={() => (note.retry!(), setNote(null))}>
                Change as admin
              </Button>
            )}
          </div>
        )}
      </Panel>
      <Panel title="Boot time" description="The last five starts of Windows." action={<SampleMark res={boots.res} />}>
        <Resolved res={boots.res} what="boot times" compact>
          {(b) => <BootBars boots={b.slice(-5)} />}
        </Resolved>
      </Panel>
    </div>
  )
}

export function BootBars({ boots }: { boots: Boot[] }) {
  if (!boots.length) return <p className="text-sm text-muted-foreground">No boots recorded yet.</p>
  const max = Math.max(...boots.map((b) => b.ms))
  const last = boots[boots.length - 1]
  return (
    <div className="flex flex-col gap-4">
      <p className="tabular text-3xl font-semibold tracking-tight">
        {(last.ms / 1000).toFixed(0)} s <span className="text-sm font-normal text-muted-foreground">last boot</span>
      </p>
      <div className="flex h-24 items-end gap-2" aria-label="Boot times">
        {boots.map((b, i) => (
          <div key={b.t} className="flex h-full flex-1 flex-col items-center justify-end gap-1">
            <div
              className={i === boots.length - 1 ? "w-full rounded-t-md bg-primary" : "w-full rounded-t-md bg-foreground/25"}
              style={{ height: `${(b.ms / max) * 100}%` }}
              title={`${new Date(b.t * 1000).toLocaleDateString()} · ${(b.ms / 1000).toFixed(1)} s`}
            />
            <span className="tabular text-[10px] text-muted-foreground">{(b.ms / 1000).toFixed(0)}s</span>
          </div>
        ))}
      </div>
    </div>
  )
}
