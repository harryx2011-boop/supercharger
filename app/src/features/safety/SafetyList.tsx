// The list of changes on the Safety page, newest first, each with its own Undo. Titles and
// details come from Supercharger's logs and render as plain text.
import { ArrowCounterClockwise, ClockCounterClockwise, Cpu, FolderSimple, Gauge, GearSix, GraphicsCard, Power, Robot, SlidersHorizontal, UserSwitch, type Icon } from "@phosphor-icons/react"
import { Focusable } from "@/components/focusable"
import { Button } from "@/components/ui/button"
import { StatusPill } from "@/components/ui/status-pill"
import { toDate } from "@/features/dashboard/levels"
import { canUndo, SOURCE, type Entry, type Source } from "./safety"

const ICON: Record<Source, Icon> = {
  tweaks: SlidersHorizontal, cuda: Cpu, move: FolderSimple, gpu: GraphicsCard, level: Gauge, service: GearSix,
  profile: UserSwitch, autostart: Power, agent_config: Robot, restore_point: ClockCounterClockwise,
}

export const when = (t: number) => toDate(t).toLocaleString("en-GB", { weekday: "short", day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" })

export function SafetyList({ entries, busy, onUndo }: { entries: Entry[]; busy: string | null; onUndo: (e: Entry) => void }) {
  if (!entries.length) return <p className="px-6 py-8 text-sm text-muted-foreground">Supercharger has not changed anything yet.</p>
  return (
    <ol className="flex flex-col divide-y">
      {entries.map((e) => {
        const I = ICON[e.source]
        return (
          <li key={e.id}>
            <Focusable id={e.id} className="rounded-none">
              <div className="flex items-center gap-4 px-6 py-4">
                <span className="flex size-9 shrink-0 items-center justify-center rounded-full bg-muted text-muted-foreground [&_svg]:size-4.5">
                  <I />
                </span>
                <span className="flex min-w-0 flex-1 flex-col">
                  <span className={e.undone ? "truncate font-medium text-muted-foreground line-through" : "truncate font-medium"}>{e.title}</span>
                  <span className="truncate text-sm text-muted-foreground">
                    {SOURCE[e.source]} · {e.detail}
                  </span>
                </span>
                <span className="tabular hidden shrink-0 text-xs text-muted-foreground sm:block">{when(e.t)}</span>
                {e.undone ? (
                  <StatusPill tone="idle" live={false}>Undone</StatusPill>
                ) : canUndo(e) ? (
                  <Button variant="outline" size="sm" className="rounded-full" data-undo-id={e.id} disabled={busy === e.id} onClick={() => onUndo(e)}>
                    <ArrowCounterClockwise /> Undo
                  </Button>
                ) : null}
              </div>
            </Focusable>
          </li>
        )
      })}
    </ol>
  )
}
