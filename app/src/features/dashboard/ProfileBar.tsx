// The active profile at a glance (plan 2026-11-09-v0.3, goal 12): which one is on and for what,
// an undo back to the one before, and the settings sheet. Re-read every 10 s.
import { useState } from "react"
import { ArrowCounterClockwise, SlidersHorizontal, UserSwitch } from "@phosphor-icons/react"
import { SampleMark } from "@/components/res-state"
import { Button } from "@/components/ui/button"
import { hasData, useCall } from "@/lib/api/call"
import { cn } from "@/lib/utils"
import { activeLine, backLabel, sampleProfiles, undoProfile, type Profiles } from "./profiles"
import { ProfilesSheet } from "./ProfilesSheet"

export function ProfileBar() {
  const prof = useCall<Profiles>("profiles_get", {}, sampleProfiles, 10_000)
  const [open, setOpen] = useState(false)
  const [note, setNote] = useState<string | null>(null)
  const r = prof.res

  async function undo() {
    const u = await undoProfile()
    setNote(u.kind === "unbuilt" ? "Undo is not available yet." : u.kind === "error" ? u.message : (u.data.message ?? (u.data.ok ? null : "Windows refused the change.")))
    prof.reload()
  }

  let line = "Reading profiles…"
  if (r?.kind === "unbuilt") line = "Profiles arrive with the next Supercharger update."
  if (r?.kind === "error") line = `Could not read profiles: ${r.message}`
  const p = hasData(r) ? r.data : null
  if (p) line = !p.service ? "Profiles need the Supercharger service, which is not running." : !p.enabled ? "Profiles are off; the dial stays where you set it." : (activeLine(p) ?? "No profile is on; the dial stays where you set it.")

  return (
    <section aria-label="Profile" className="flex flex-wrap items-center gap-x-4 gap-y-2 rounded-3xl border bg-card px-7 py-4">
      <UserSwitch className={cn("size-5 shrink-0", p?.active ? "text-primary" : "text-muted-foreground")} />
      <span className="min-w-0 flex-1 text-sm">
        {line}
        {note && <span className="ml-2 text-muted-foreground" role="status">{note}</span>}
      </span>
      <SampleMark res={r} />
      {p?.active && (
        <Button variant="outline" size="sm" className="rounded-full" onClick={undo}>
          <ArrowCounterClockwise /> {backLabel(p)}
        </Button>
      )}
      {p && (
        <Button variant="outline" size="sm" className="rounded-full" onClick={() => setOpen(true)}>
          <SlidersHorizontal /> Edit profiles
        </Button>
      )}
      {p && <ProfilesSheet open={open} onOpenChange={setOpen} data={p} onSaved={prof.reload} />}
    </section>
  )
}
