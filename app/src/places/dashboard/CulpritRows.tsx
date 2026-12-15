import type { Culprit } from "@/features/dashboard/culprits"
import { Button } from "@/ui/Button"
import { Row } from "@/ui/Row"
import { culpritSentence, CULPRIT_COLUMNS } from "./dashboard-rules"

/** Every fix button sits in a slot this wide, so the five readings line up from row to row. */
const FIX_SLOT = 176

/** The five readings share one inner grid, so the header and every row cut the same columns. */
const INNER = CULPRIT_COLUMNS.map((c) => `${c.width}px`).join(" ")
const READINGS_WIDTH = CULPRIT_COLUMNS.reduce((sum, c) => sum + c.width, 0) + (CULPRIT_COLUMNS.length - 1) * 20
const HEAD_GRID = `minmax(0,1fr) ${READINGS_WIDTH}px ${FIX_SLOT}px`

/** Column names, drawn only when the rows have their readings beside the name (the same 820 px rule as the rows). */
function ColumnHead() {
  return (
    <div className="@container" aria-hidden>
      <div className="hidden h-9 items-center gap-x-5 border-b border-border px-3 text-14 text-muted-foreground @min-[820px]:grid" style={{ gridTemplateColumns: HEAD_GRID }}>
        <span>App</span>
        <span className="grid gap-x-5 text-right" style={{ gridTemplateColumns: INNER }}>
          {CULPRIT_COLUMNS.map((c) => (
            <span key={c.label}>{c.label}</span>
          ))}
        </span>
        <span />
      </div>
    </div>
  )
}

/** The five readings of one app; under 820 px they sit below the name, so each carries its own name there. */
function Readings({ c }: { c: Culprit }) {
  return (
    <span className="grid gap-x-5 text-right" style={{ gridTemplateColumns: INNER }}>
      {CULPRIT_COLUMNS.map((col) => (
        <span key={col.label} className="whitespace-nowrap" aria-label={col.label}>
          <span className="block font-mono text-14 tabular-nums">{col.cell(c)}</span>
          <span aria-hidden className="block text-12 text-muted-foreground @min-[820px]:hidden">
            {col.label}
          </span>
        </span>
      ))}
    </span>
  )
}

type Props = { rows: Culprit[]; onFix: (c: Culprit) => void }

/** One ruled row per app: its name and reasons, five readings in mono, and the one fix at the right edge. */
export function CulpritRows({ rows, onFix }: Props) {
  return (
    <div role="table" aria-label="Apps working your PC hardest">
      <ColumnHead />
      {rows.map((c) => (
        <Row
          key={c.app}
          title={<span className="block truncate" title={c.app}>{c.app}</span>}
          sentence={culpritSentence(c)}
          columns={[{ width: READINGS_WIDTH, children: <Readings c={c} /> }]}
          control={
            <div className="flex justify-end" style={{ minWidth: FIX_SLOT }}>
              <Button onClick={() => onFix(c)}>{c.fix.label}</Button>
            </div>
          }
        />
      ))}
    </div>
  )
}
