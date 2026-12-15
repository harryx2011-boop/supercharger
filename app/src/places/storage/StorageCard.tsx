// The Storage card (spec S17, S18, S20), after the storage-cleanup sheet: the used figure, one
// line under it, a dot bar cut by category, the legend, and one piece of advice with one action.
// Which category is lit is hover or focus on a legend row or a bar block; a click keeps it lit.
// Shell: a bare hairline section. The registry's Card and Panel add a title row, ring and shadow
// the Ledger look does not have, and no part draws a category dot bar (searched).
import { useState } from "react"
import type { CategoryTotal, Drive, Junk } from "@/features/storage/api"
import { applyFreed, inOrder, motionPlan, pickSuggestion, previewItems, previewTotal, statusView } from "@/features/storage/storageCard"
import { categoryById } from "@/features/storage/categories"
import { bytes } from "@/lib/format"
import { useMedia } from "@/lib/use-media"
import { RunStages, stagesAt } from "@/ui/RunStages"
import { AdviceRow } from "./AdviceRow"
import { CardHead } from "./CardHead"
import { ClearPreview } from "./ClearPreview"
import { DotBar } from "./DotBar"
import { Legend } from "./Legend"
import { StatusLine } from "./StatusLine"
import { useClear } from "./useClear"

type Props = {
  drive: Drive
  junk: Junk[]
  /** Bytes per category: partial while scanning, the result after. */
  categories: CategoryTotal[]
  scanning: boolean
  /** The folder being read while scanning. */
  path: string
  scanError: string | null
  /** A new value forgets what earlier cleans freed: the scan that just finished knows better. */
  resetKey: unknown
  onRescan: () => void
  onCancel: () => void
  /** Controlled hover, for the one who owns it; left out, the card keeps its own. */
  active?: string | null
  onActive?: (id: string | null) => void
}

export function StorageCard({ drive, junk, categories, scanning, path, scanError, resetKey, onRescan, onCancel, active, onActive }: Props) {
  const reduced = useMedia("(prefers-reduced-motion: reduce)")
  const plan = motionPlan(reduced)
  const clear = useClear(junk, resetKey)
  const [hover, setHover] = useState<string | null>(null)
  const [pinned, setPinned] = useState<string | null>(null)
  const lit = active !== undefined ? active : (hover ?? pinned)
  const setLit = (id: string | null) => (onActive ? onActive(id) : setHover(id))

  const cats = inOrder(applyFreed(categories, clear.freedByCategory))
  const found = cats.reduce((a, c) => a + c.bytes, 0)
  const freed = Object.values(clear.freedByCategory).reduce((a, b) => a + b, 0)
  const used = Math.max(0, drive.totalBytes - drive.freeBytes - freed)
  const running = clear.state.step === "emptying"
  const run = clear.state.step === "emptying" ? clear.state : null
  const stages = run ? stagesAt(clear.runItems, run.index, (j) => bytes(j.bytes), (_, s) => (s === "done" ? "Cleared" : s === "active" ? "Clearing" : "")) : null
  const items = clear.state.step === "preview" ? previewItems(clear.state.id, clear.junk).filter((j) => j.bytes > 0) : null

  return (
    <section aria-label="Storage by category" className="rounded-lg border border-border bg-card px-8 pt-7 pb-5">
      <CardHead bytes={scanning ? found : used} total={drive.totalBytes} scanning={scanning} counting={plan.countUp && (scanning || running)} onRescan={onRescan} />
      <div className="mt-1.5 mb-4">
        <StatusLine view={statusView({ drive, cats, scanning, path, scanError, clear: clear.state, active: lit })} onCancel={onCancel} />
      </div>
      <DotBar cats={cats} capacity={drive.totalBytes} active={lit} onActive={setLit} closing={running} reduced={reduced} />
      <div className="mt-5">
        {run && stages ? (
          <RunStages label="What is being cleared" stages={stages} hue={categoryById.get(run.id)?.color ?? "var(--foreground)"} />
        ) : items ? (
          <ClearPreview items={items} ticked={clear.ticked} onToggle={clear.toggle} />
        ) : (
          <Legend cats={cats} active={lit} pinned={pinned} onHover={setLit} onPin={(id) => setPinned((p) => (p === id ? null : id))} />
        )}
      </div>
      <AdviceRow
        scanning={scanning}
        clear={clear.state}
        pick={scanning || scanError ? null : pickSuggestion(cats)}
        tickedBytes={previewTotal(items ?? [], clear.ticked)}
        current={(id) => cats.find((c) => c.id === id)?.bytes ?? 0}
        onOpen={(id) => (setLit(null), clear.open(id))}
        onClose={clear.close}
        onRun={(id) => (setLit(null), void clear.run(id))}
      />
    </section>
  )
}
