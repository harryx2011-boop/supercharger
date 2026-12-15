// The one line under the figure: free space at rest, a category's size and finding on hover,
// the folder being read while scanning, the item being emptied, and what the last run did.
import { categoryById } from "@/features/storage/categories"
import { ALMOST_FULL, type StatusView } from "@/features/storage/storageCard"
import { bytes } from "@/lib/format"
import { cn } from "@/lib/utils"
import { Button } from "@/ui/Button"

type Props = { view: StatusView; onCancel?: () => void }

export function StatusLine({ view, onCancel }: Props) {
  const live = view.kind === "emptying" || view.kind === "done" || view.kind === "failed"
  return (
    <p role="status" aria-live={live ? "polite" : "off"} className={cn("flex h-7 min-w-0 items-center gap-2.5 text-14 whitespace-nowrap", view.kind === "failed" ? "text-destructive" : "text-muted-foreground")}>
      {view.kind === "hover" && <Hover view={view} />}
      {view.kind === "scanning" && (
        <>
          <span className="shrink-0 font-semibold text-foreground">Calculating</span>
          <span className="min-w-0 truncate font-mono text-12" title={view.path}>
            {view.path}
          </span>
          {onCancel && (
            <Button variant="text" className="-mr-2 ml-auto h-7 px-2 text-14" onClick={onCancel}>
              Cancel
            </Button>
          )}
        </>
      )}
      {view.kind === "emptying" && (
        <>
          <span className="shrink-0 font-semibold text-foreground">{`Emptying ${view.name}`}</span>
          <span className="font-mono text-12 tabular-nums">
            {`${view.index + 1} of ${view.of}`}
          </span>
        </>
      )}
      {view.kind === "rest" && view.text.startsWith(ALMOST_FULL) ? (
        <>
          <span className="shrink-0 font-semibold text-status-warn">{ALMOST_FULL}</span>
          <span className="truncate">{view.text.slice(ALMOST_FULL.length).trim()}</span>
        </>
      ) : (
        (view.kind === "rest" || view.kind === "done" || view.kind === "failed") && <span className="truncate">{view.text}</span>
      )}
    </p>
  )
}

function Hover({ view }: { view: Extract<StatusView, { kind: "hover" }> }) {
  const k = categoryById.get(view.id)
  if (!k) return null
  return (
    <>
      <span aria-hidden className="size-2.5 shrink-0 rounded-full" style={{ background: k.color }} />
      <span className="shrink-0 font-semibold text-foreground">{k.label}</span>
      <span className="shrink-0 font-mono text-12 tabular-nums text-foreground">{bytes(view.bytes)}</span>
      <span className="min-w-0 truncate">{view.finding}</span>
    </>
  )
}
