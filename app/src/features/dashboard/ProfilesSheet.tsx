// The profiles settings sheet (plan 2026-11-09-v0.3, goal 12): each profile's level, cleaner
// pause, recorder and the apps that start it, with the changes listed above Save. shadcn sheet.
import { useEffect, useState } from "react"
import { FloppyDisk } from "@phosphor-icons/react"
import { Button } from "@/components/ui/button"
import { Segmented } from "@/components/ui/segmented"
import { Sheet, SheetContent, SheetDescription, SheetFooter, SheetHeader, SheetTitle } from "@/components/ui/sheet"
import { StatusPill } from "@/components/ui/status-pill"
import { Switch } from "@/components/ui/switch"
import { Textarea } from "@/components/ui/textarea"
import { failText } from "@/lib/api/reply"
import { LEVEL_NAME, parseTriggers, profileChanges, saveProfiles, type Profile, type Profiles } from "./profiles"

const LEVELS = (["quiet", "balanced", "max", "surge"] as const).map((v) => ({ value: v, label: v === "surge" ? <span className="text-surge">Surge</span> : LEVEL_NAME[v] }))
const RECORDER = [
  { value: "normal", label: "Normal" },
  { value: "sensitive", label: "Sensitive" },
]

type Props = { open: boolean; onOpenChange: (v: boolean) => void; data: Profiles; onSaved: () => void }

export function ProfilesSheet({ open, onOpenChange, data, onSaved }: Props) {
  const [draft, setDraft] = useState(data)
  const [texts, setTexts] = useState<Record<string, string>>({})
  const [busy, setBusy] = useState(false)
  const [note, setNote] = useState<string | null>(null)

  useEffect(() => {
    if (!open) return
    setDraft(data)
    setTexts(Object.fromEntries(data.profiles.map((p) => [p.id, p.triggers.join("\n")])))
    setNote(null)
  }, [open]) // eslint-disable-line react-hooks/exhaustive-deps

  const edit = (id: string, patch: Partial<Profile>) => setDraft((d) => ({ ...d, profiles: d.profiles.map((p) => (p.id === id ? { ...p, ...patch } : p)) }))
  const changes = profileChanges(data, draft)

  async function save() {
    setBusy(true)
    const r = await saveProfiles(draft)
    setBusy(false)
    if (r.kind === "unbuilt") return setNote("Saving profiles is not available yet.")
    if (r.kind === "error") return setNote(failText(r.message, "Windows refused the change."))
    if (!r.data.ok) return setNote(failText(r.data.message, "Windows refused the change."))
    setNote(r.data.message ?? "Saved.")
    onSaved()
  }

  return (
    <Sheet open={open} onOpenChange={onOpenChange}>
      <SheetContent className="w-full gap-0 sm:max-w-md">
        <SheetHeader className="border-b px-6 py-5">
          <SheetTitle className="text-lg font-semibold">Profiles</SheetTitle>
          <SheetDescription>A profile turns on when its app starts and hands back 10 s after the app closes.</SheetDescription>
        </SheetHeader>
        <div className="flex flex-1 flex-col gap-4 overflow-y-auto px-6 py-5">
          <label className="flex items-center justify-between gap-3 text-sm font-medium">
            Switch profiles on their own
            <Switch checked={draft.enabled} onCheckedChange={(v) => setDraft((d) => ({ ...d, enabled: v }))} />
          </label>
          {draft.profiles.map((p) => (
            <section key={p.id} aria-label={p.name} className="flex flex-col gap-3 rounded-2xl border p-4">
              <p className="flex items-center gap-2 font-medium">
                {p.name}
                {data.active?.id === p.id && <StatusPill tone="ok" live={false}>On now</StatusPill>}
              </p>
              <Segmented aria-label={`${p.name} level`} size="sm" options={LEVELS} value={p.level} onValueChange={(v) => edit(p.id, { level: v as Profile["level"] })} />
              <Toggle label="Turns on for any game" checked={p.games} onChange={(v) => edit(p.id, { games: v })} />
              <Toggle label="Skips the Optimize run when it turns on" checked={p.pauseCleaner} onChange={(v) => edit(p.id, { pauseCleaner: v })} />
              <div className="flex items-center justify-between gap-3 text-sm">
                <span className="text-muted-foreground">Stutter recorder</span>
                <Segmented aria-label={`${p.name} stutter recorder`} size="sm" options={RECORDER} value={p.recorder} onValueChange={(v) => edit(p.id, { recorder: v as Profile["recorder"] })} />
              </div>
              <label className="flex flex-col gap-1.5 text-sm text-muted-foreground">
                Turns on for these apps, one per line
                <Textarea
                  rows={3}
                  value={texts[p.id] ?? ""}
                  placeholder="python.exe"
                  className="font-mono text-xs text-foreground"
                  onChange={(e) => (setTexts((t) => ({ ...t, [p.id]: e.target.value })), edit(p.id, { triggers: parseTriggers(e.target.value) }))}
                />
              </label>
            </section>
          ))}
        </div>
        <SheetFooter className="border-t px-6 py-4">
          {changes.length > 0 && (
            <ul className="flex list-disc flex-col gap-0.5 pl-4 text-sm text-muted-foreground" aria-label="Save will change">
              {changes.map((c) => <li key={c}>{c}</li>)}
            </ul>
          )}
          {note && <p className="text-sm text-muted-foreground" role="status">{note}</p>}
          <div className="flex items-center gap-3">
            <span className="text-xs text-muted-foreground">Windows asks for permission once. Each switch is listed on the Safety page.</span>
            <Button className="ml-auto rounded-full" disabled={busy || !changes.length} onClick={save}>
              <FloppyDisk /> Save
            </Button>
          </div>
        </SheetFooter>
      </SheetContent>
    </Sheet>
  )
}

function Toggle({ label, checked, onChange }: { label: string; checked: boolean; onChange: (v: boolean) => void }) {
  return (
    <label className="flex items-center justify-between gap-3 text-sm">
      <span className="text-muted-foreground">{label}</span>
      <Switch checked={checked} onCheckedChange={onChange} />
    </label>
  )
}
