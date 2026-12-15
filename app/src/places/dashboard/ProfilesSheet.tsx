import { useEffect, useState, type ReactNode } from "react"
import { Dialog } from "radix-ui"
import { X } from "@phosphor-icons/react"
import { failText } from "@/lib/api/reply"
import { LEVEL_NAME, SKIP_OPTIMIZE_LABEL, parseTriggers, profileChanges, saveProfiles, type Profile, type Profiles } from "@/features/dashboard/profiles"
import { Button } from "@/ui/Button"
import { RiskFilter } from "@/ui/RiskFilter"
import { Switch } from "@/ui/Switch"
import { LEVEL_OPTIONS } from "./dashboard-rules"

const RECORDER = [
  { id: "normal", label: "Normal" },
  { id: "sensitive", label: "Sensitive" },
]

type Props = { open: boolean; onOpenChange: (v: boolean) => void; data: Profiles; onSaved: () => void }

/** One line of the sheet: what it is at the left, its control at the right, a hairline under it. */
function Line({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="flex min-h-12 items-center justify-between gap-4 border-b border-border py-2">
      <span className="text-14">{label}</span>
      <div className="flex items-center gap-3">{children}</div>
    </div>
  )
}

function Toggle({ label, checked, onChange }: { label: string; checked: boolean; onChange: (v: boolean) => void }) {
  return (
    <Line label={label}>
      <span className="w-8 text-right text-14 text-muted-foreground">{checked ? "On" : "Off"}</span>
      <Switch checked={checked} onCheckedChange={onChange} label={label} />
    </Line>
  )
}

/** The profiles panel: each profile's level, cleaner pause, recorder and the apps that start it, with the changes listed above Save. */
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
    <Dialog.Root open={open} onOpenChange={onOpenChange}>
      <Dialog.Portal>
        <Dialog.Overlay className="fixed inset-0 z-50 bg-background/80 data-[state=open]:animate-in data-[state=open]:fade-in-0" />
        <Dialog.Content className="fixed inset-y-0 right-0 z-50 flex w-full max-w-md flex-col border-l border-line-hi bg-popover data-[state=open]:animate-in data-[state=open]:slide-in-from-right">
          <div className="flex items-start justify-between gap-4 border-b border-border px-6 py-5">
            <div className="flex flex-col gap-1.5">
              <Dialog.Title className="text-20 font-semibold">Profiles</Dialog.Title>
              <Dialog.Description className="text-14 text-fg-2">A profile turns on when its app starts and hands back 10 s after the app closes.</Dialog.Description>
            </div>
            <Dialog.Close aria-label="Close" className="focus-ring press -mt-1 -mr-2 flex size-9 items-center justify-center rounded-sm text-muted-foreground hover:bg-hover-hi hover:text-foreground">
              <X aria-hidden className="size-4" />
            </Dialog.Close>
          </div>
          <div className="scroll-thin flex flex-1 flex-col gap-8 overflow-y-auto px-6 py-5">
            <Toggle label="Switch profiles on their own" checked={draft.enabled} onChange={(v) => setDraft((d) => ({ ...d, enabled: v }))} />
            {draft.profiles.map((p) => (
              <section key={p.id} aria-label={p.name} className="flex flex-col">
                <h3 className="flex items-baseline gap-3 pb-1 text-16 font-semibold">
                  {p.name}
                  {data.active?.id === p.id && <span className="text-14 font-normal text-status-ok">On now</span>}
                </h3>
                <Line label="Level">
                  <RiskFilter label={`${p.name} level`} options={LEVEL_OPTIONS} value={p.level} onChange={(v) => edit(p.id, { level: v as keyof typeof LEVEL_NAME })} />
                </Line>
                <Toggle label="Turns on for any game" checked={p.games} onChange={(v) => edit(p.id, { games: v })} />
                <Toggle label={SKIP_OPTIMIZE_LABEL}checked={p.pauseCleaner} onChange={(v) => edit(p.id, { pauseCleaner: v })} />
                <Line label="Stutter recorder">
                  <RiskFilter label={`${p.name} stutter recorder`} options={RECORDER} value={p.recorder} onChange={(v) => edit(p.id, { recorder: v as Profile["recorder"] })} />
                </Line>
                <label className="flex flex-col gap-2 py-3 text-14">
                  Turns on for these apps, one per line
                  <textarea
                    rows={3}
                    value={texts[p.id] ?? ""}
                    placeholder="python.exe"
                    className="focus-ring w-full resize-y rounded-sm border border-input bg-transparent px-3 py-2 font-mono text-14"
                    onChange={(e) => (setTexts((t) => ({ ...t, [p.id]: e.target.value })), edit(p.id, { triggers: parseTriggers(e.target.value) }))}
                  />
                </label>
              </section>
            ))}
          </div>
          <div className="flex flex-col gap-3 border-t border-border px-6 py-4">
            {changes.length > 0 && (
              <ul className="flex list-disc flex-col gap-0.5 pl-4 text-14 text-fg-2" aria-label="Save will change">
                {changes.map((c) => (
                  <li key={c}>{c}</li>
                ))}
              </ul>
            )}
            {note && (
              <p className="text-14 text-fg-2" role="status">
                {note}
              </p>
            )}
            <div className="flex items-center justify-between gap-3">
              <span className="text-14 text-muted-foreground">Windows asks once. Each switch is listed on the Safety page.</span>
              <Button variant="action" disabled={busy || !changes.length} onClick={save}>
                Save
              </Button>
            </div>
          </div>
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  )
}
