import { sections, type Listing } from "@/features/customize/customize"
import { hasData, type Res } from "@/lib/api/call"
import { Button } from "@/ui/Button"
import { Notice } from "@/ui/Notice"
import { RowSkeleton } from "@/ui/RowSkeleton"
import { Section } from "@/ui/Section"
import { SettingRow } from "./SettingRow"

type SettingsPaneProps = {
  res: Res<Listing> | null
  reload: () => void
  q: string
  queue: Map<string, string>
  busy: boolean
  onChange: (id: string, state: string) => void
  onClearSearch: () => void
  /** Settings changed since Explorer last restarted. */
  explorerPending: number
  explorerBusy: boolean
  explorerError?: string
  onRestartExplorer: () => void
}

/** The Windows settings tab: one section per group, rows that wait for the same Apply as the tweaks. */
export function SettingsPane({ res, reload, q, queue, busy, onChange, onClearSearch, explorerPending, explorerBusy, explorerError, onRestartExplorer }: SettingsPaneProps) {
  if (!res) return <RowSkeleton />
  if (res.kind === "unbuilt") return <Notice kind="error" message="This build cannot change Windows settings yet." />
  if (res.kind === "error") return <Notice kind="error" message={`Could not read your settings. ${res.message}`} action={{ label: "Retry", onClick: reload }} />
  if (!hasData(res)) return null

  const groups = sections(res.data, q)
  return (
    <div className="flex flex-col gap-8">
      {explorerPending > 0 && (
        <div role="status" className="flex min-h-18 items-center justify-between gap-4 border-b border-border px-3 py-2.5 text-14 text-fg-2">
          <p className="min-w-0">
            {explorerError ?? `Explorer needs a restart to show ${explorerPending} change${explorerPending === 1 ? "" : "s"}.`}
          </p>
          <Button onClick={onRestartExplorer} disabled={explorerBusy}>
            {explorerBusy ? "Restarting…" : "Restart Explorer"}
          </Button>
        </div>
      )}
      {groups.length === 0 ? (
        <Notice kind="empty" message={`No settings match "${q.trim()}".`} action={{ label: "Clear search", onClick: onClearSearch }} />
      ) : (
        groups.map(({ group, rows }) => (
          <Section key={group} title={group}>
            {rows.map((s) => (
              <SettingRow key={s.id} s={s} queued={queue.get(s.id)} busy={busy} onChange={(state) => onChange(s.id, state)} />
            ))}
          </Section>
        ))
      )}
    </div>
  )
}
