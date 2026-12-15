// The steps of a run as a ruled list: waiting steps are muted, the active one is full strength,
// finished ones keep a dimmed dot in the run's colour. One dot per step, no spinner.
import { cn } from "@/lib/utils"

export type StageState = "pending" | "active" | "done" | "fail"
export type Stage = { id: string; name: string; /** Muted text after the name, such as a size. */ note?: string; /** Right-hand text: progress, a time or a result. */ status?: string; state: StageState }

type Props = { label: string; stages: Stage[]; /** The colour of the dot of an active or finished step. */ hue: string }

export const markStyle = (state: StageState, hue: string) =>
  state === "pending" ? { borderColor: "var(--border)" } : state === "fail" ? { background: "var(--destructive)", borderColor: "var(--destructive)" } : { background: hue, borderColor: hue, opacity: state === "done" ? 0.55 : 1 }

export function RunStages({ label, stages, hue }: Props) {
  return (
    <ol aria-label={label} className="border-t border-border">
      {stages.map((s) => (
        <li key={s.id} data-state={s.state} aria-current={s.state === "active" ? "step" : undefined} className={cn("grid min-h-11 grid-cols-[22px_minmax(0,1fr)_auto] items-center gap-3 border-b border-border text-14", s.state === "pending" ? "text-muted-foreground" : "text-foreground")}>
          <span aria-hidden className="size-2.5 justify-self-center rounded-full border-[1.5px] transition-[background-color,border-color,opacity] duration-(--dur-fast) ease-(--ease-out)" style={markStyle(s.state, hue)} />
          <span className="min-w-0 truncate font-medium">
            {s.name}
            {s.note && <span className="ml-1.5 font-normal text-muted-foreground">{s.note}</span>}
          </span>
          <span className={cn("font-mono text-12 tabular-nums", s.state === "fail" ? "text-destructive" : "text-muted-foreground", s.state === "active" && "text-foreground")}>{s.status}</span>
        </li>
      ))}
    </ol>
  )
}

/** Steps of a run by position: before `index` done, at it active, after it pending. */
export function stagesAt<T extends { id: string; name: string }>(items: T[], index: number, note: (item: T) => string, status: (item: T, state: StageState) => string): Stage[] {
  return items.map((item, i) => {
    const state: StageState = i < index ? "done" : i === index ? "active" : "pending"
    return { id: item.id, name: item.name, note: note(item), status: status(item, state), state }
  })
}
