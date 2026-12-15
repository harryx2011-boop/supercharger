import { Button } from "@/ui/Button"
import { Range } from "./Range"

type CurveToolbarProps = {
  capIdx: number
  max: number
  readout: string
  changed: boolean
  onCapIdx: (i: number) => void
  onCap: () => void
  onUndo: () => void
}

export function CurveToolbar({ capIdx, max, readout, changed, onCapIdx, onCap, onUndo }: CurveToolbarProps) {
  return (
    <div className="flex flex-wrap items-center gap-4">
      <div className="flex min-w-64 flex-1 items-center gap-3 text-14">
        <span className="text-muted-foreground">Cap at</span>
        <Range className="flex-1" label="Cap voltage" value={capIdx} min={0} max={max} step={1} onChange={onCapIdx} />
        <span className="w-40 text-right font-mono tabular">{readout}</span>
      </div>
      <Button onClick={onCap}>Cap curve here</Button>
      <Button variant="text" disabled={!changed} onClick={onUndo}>
        Undo edits
      </Button>
    </div>
  )
}
