import { setByOd } from "@/features/tweaks/change"
import { keepPicked } from "@/features/tweaks/pick"
import type { Queue, Tweak } from "@/features/tweaks/queue"
import { hasData, type Res } from "@/lib/api/call"
import type { OdSync } from "@/lib/use-od-sync"
import { Notice } from "@/ui/Notice"
import { RowSkeleton } from "@/ui/RowSkeleton"
import { emptyState, hiddenMatches, tweakRows, type Filters } from "./filter"
import { TweakRow } from "./TweakRow"

type TweaksPaneProps = {
  res: Res<Tweak[]> | null
  reload: () => void
  filters: Filters
  /** The open tab's label, for the empty-risk sentence. */
  tabLabel: string
  queue: Queue
  openId: string | null
  onOpen: (id: string | null) => void
  onSwitch: (t: Tweak, on: boolean) => void
  busy: boolean
  od: OdSync
  onClearSearch: () => void
  onClearRisk: () => void
}

/** The category tabs' list: five skeleton rows while loading, the reason and Retry on a failed read, the rows, or the empty line. */
export function TweaksPane({ res, reload, filters, tabLabel, queue, openId, onOpen, onSwitch, busy, od, onClearSearch, onClearRisk }: TweaksPaneProps) {
  if (!res) return <RowSkeleton />
  if (res.kind === "unbuilt") return <Notice kind="error" message="This build cannot list tweaks yet." />
  if (res.kind === "error") return <Notice kind="error" message={`Could not read the tweaks. ${res.message}`} action={{ label: "Retry", onClick: reload }} />
  if (!hasData(res)) return null

  const rows = tweakRows(res.data, filters)
  if (rows.length === 0) {
    const e = emptyState(filters, tabLabel, hiddenMatches(res.data, filters))
    return (
      <Notice
        kind="empty"
        message={
          <>
            {e.message}
            {e.extra && <span className="block text-muted-foreground">{e.extra}</span>}
          </>
        }
        action={e.clear === "search" ? { label: "Clear search", onClick: onClearSearch } : e.clear === "risk" ? { label: "Any risk", onClick: onClearRisk } : undefined}
      />
    )
  }

  const open = keepPicked(openId, rows)
  return (
    <div>
      {rows.map((t) => (
        <TweakRow
          key={t.id}
          t={t}
          queued={queue.get(t.id)}
          expanded={t.id === open}
          onToggle={() => onOpen(t.id === open ? null : t.id)}
          onSwitch={(on) => onSwitch(t, on)}
          busy={busy}
          odSet={setByOd(t, od)}
        />
      ))}
    </div>
  )
}
