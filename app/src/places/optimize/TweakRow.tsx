import { changeLine } from "@/features/tweaks/change"
import type { Tweak } from "@/features/tweaks/queue"
import { cn } from "@/lib/utils"
import { Row } from "@/ui/Row"
import { tweakView } from "./applyBar"
import { costWords } from "./detail"
import { riskOf, type Risk } from "./filter"
import { RowControl } from "./RowControl"
import { TweakDetail } from "./TweakDetail"

const RISK_WORD: Record<Risk, { word: string; tone: string }> = {
  low: { word: "Low", tone: "text-muted-foreground" },
  medium: { word: "Medium", tone: "text-status-warn" },
  high: { word: "High", tone: "text-destructive" },
}

type TweakRowProps = {
  t: Tweak
  /** The queued target state, when this row waits for Apply. */
  queued: boolean | undefined
  expanded: boolean
  onToggle: () => void
  onSwitch: (on: boolean) => void
  busy: boolean
  odSet: boolean
}

/** The exact change in mono (old value muted, new value bright), then the cost words under it. */
function ChangeCell({ t }: { t: Tweak }) {
  const line = changeLine(t)
  const costs = costWords(t)
  return (
    <>
      {line && (
        <p className="font-mono text-14 break-words" data-change>
          <span className="text-foreground">{line.name}</span> <span className="text-muted-foreground tabular-nums">{line.from}</span>
          <span aria-label="becomes"> → </span>
          <span className="text-foreground tabular-nums">{line.to}</span>
        </p>
      )}
      {line && line.more > 0 && (
        <p className="text-12 text-muted-foreground">
          and {line.more} more value{line.more === 1 ? "" : "s"}
        </p>
      )}
      {costs.length > 0 && <p className="text-12 text-muted-foreground">{costs.join(", ")}</p>}
    </>
  )
}

/** One tweak as a ruled row: name and sentence, the exact change, the risk word, the state word and the switch. */
export function TweakRow({ t, queued, expanded, onToggle, onSwitch, busy, odSet }: TweakRowProps) {
  const view = tweakView(t, queued)
  const risk = RISK_WORD[riskOf(t)]
  return (
    <Row
      title={t.name}
      sentence={t.what}
      columns={[
        { width: 270, children: <ChangeCell t={t} /> },
        { width: 72, children: <span className={cn("text-14 @max-[819px]:hidden", risk.tone)}>{risk.word}</span> },
      ]}
      control={<RowControl view={view} label={t.name} onChange={onSwitch} busy={busy} lead={<span className={cn("w-16 text-right text-14 @min-[820px]:hidden", risk.tone)}>{risk.word}</span>} />}
      expanded={expanded}
      onToggle={onToggle}
      detail={<TweakDetail t={t} odSet={odSet} />}
      disabled={view.locked}
      pending={view.pending}
    />
  )
}
