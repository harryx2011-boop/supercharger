import { useState } from "react"
import { hasData, useCall } from "@/lib/api/call"
import { activeLine, backLabel, sampleProfiles, undoProfile, type Profiles } from "@/features/dashboard/profiles"
import { Button } from "@/ui/Button"
import { Row } from "@/ui/Row"
import { RowSkeleton } from "@/ui/RowSkeleton"
import { Section } from "@/ui/Section"
import { StatusLine } from "../apps/StatusLine"
import { ProfilesSheet } from "./ProfilesSheet"

/** What the row says, from the state of the profiles. */
export function profileLine(res: ReturnType<typeof useCall<Profiles>>["res"]): { line: string; data: Profiles | null } {
  if (!res) return { line: "Reading profiles…", data: null }
  if (res.kind === "unbuilt") return { line: "Profiles arrive with the next Supercharger update.", data: null }
  if (res.kind === "error") return { line: `Could not read profiles: ${res.message}`, data: null }
  const p = res.data
  if (!p.service) return { line: "Profiles need the Supercharger service, which is not running.", data: p }
  if (!p.enabled) return { line: "Profiles are off; the level stays where you set it.", data: p }
  return { line: activeLine(p) ?? "No profile is on; the level stays where you set it.", data: p }
}

/** The active profile on one row: which one is on and for what, an undo back to the level before, and the editor. Re-read every 10 s. */
export function ProfileSection() {
  const prof = useCall<Profiles>("profiles_get", {}, sampleProfiles, 10_000)
  const [open, setOpen] = useState(false)
  const [note, setNote] = useState<string | null>(null)
  const { line, data } = profileLine(prof.res)
  const p = hasData(prof.res) ? prof.res.data : null

  async function undo() {
    const u = await undoProfile()
    setNote(u.kind === "unbuilt" ? "Undo is not available yet." : u.kind === "error" ? u.message : (u.data.message ?? (u.data.ok ? null : "Windows refused the change.")))
    prof.reload()
  }

  return (
    <Section title="Profile">
      {!prof.res ? (
        <RowSkeleton count={1} />
      ) : (
        <Row
          title={line}
          sentence="Profiles set the level for you while a game or an AI app runs."
          control={
            <>
              {p?.active && <Button onClick={undo}>{backLabel(p)}</Button>}
              {data && <Button onClick={() => setOpen(true)}>Edit profiles</Button>}
            </>
          }
        />
      )}
      {note && <StatusLine text={note} />}
      {data && <ProfilesSheet open={open} onOpenChange={setOpen} data={data} onSaved={prof.reload} />}
    </Section>
  )
}
