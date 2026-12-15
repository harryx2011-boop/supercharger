import { useId, type CSSProperties, type ReactNode } from "react"
import { cn } from "@/lib/utils"

type RowColumn = { width: number; children: ReactNode }

type RowProps = {
  title: ReactNode
  /** One muted sentence under the title. */
  sentence: ReactNode
  /** Fixed-width middle columns. Below 820 px of row width (900 px of main, less the gutters) they move under the sentence. */
  columns?: RowColumn[]
  /** The trailing slot at the right edge: the state word and the switch. Clicks in it never toggle the row. */
  control?: ReactNode
  /** Set `onToggle` to make the row expandable; the parent owns which row is open. */
  expanded?: boolean
  onToggle?: () => void
  /** Shown under the row while `expanded`. */
  detail?: ReactNode
  disabled?: boolean
  pending?: boolean
}

/** The grid-template-columns of a row: the text, the fixed columns, then the control at its own width. */
export function rowColumns(widths: number[] = []): string {
  return ["minmax(0,1fr)", ...widths.map((w) => `${w}px`), "auto"].join(" ")
}

/** A ruled row, 72 px minimum with a hairline under it and no card box. Click the row or press Enter on its title to expand it. */
export function Row({ title, sentence, columns, control, expanded = false, onToggle, detail, disabled, pending }: RowProps) {
  const detailId = useId()
  const text = (
    <>
      <span className={cn("block text-16 font-semibold", disabled && "text-muted-foreground")}>{title}</span>
      <span className="block text-14 text-muted-foreground">{sentence}</span>
    </>
  )
  return (
    <div className="@container border-b border-border" data-disabled={disabled || undefined} data-pending={pending || undefined}>
      <div
        onClick={onToggle}
        style={{ "--cols": rowColumns(columns?.map((c) => c.width)) } as CSSProperties}
        className={cn(
          "grid min-h-18 grid-cols-[minmax(0,1fr)_auto] items-center gap-x-5 gap-y-1 px-3 py-2.5 transition-colors duration-(--dur-fast) ease-(--ease-out) @min-[820px]:grid-cols-(--cols)",
          onToggle && "cursor-pointer hover:bg-card",
          expanded && "bg-card",
        )}
      >
        {onToggle ? (
          <button
            type="button"
            aria-expanded={expanded}
            aria-controls={expanded ? detailId : undefined}
            className="focus-ring min-w-0 text-left"
          >
            {text}
          </button>
        ) : (
          <div className="min-w-0">{text}</div>
        )}
        {columns && (
          <div className="col-span-2 row-start-2 flex flex-wrap gap-x-5 gap-y-1 @min-[820px]:contents">
            {columns.map((c, i) => (
              <div key={i} className="min-w-0" style={{ width: c.width }}>
                {c.children}
              </div>
            ))}
          </div>
        )}
        {control && (
          <div
            onClick={(e) => e.stopPropagation()}
            className="col-start-2 row-start-1 flex items-center justify-end gap-3 @min-[820px]:col-start-auto @min-[820px]:row-start-auto"
          >
            {control}
          </div>
        )}
      </div>
      {onToggle && expanded && (
        <div id={detailId} className="px-3 pb-4">
          {detail}
        </div>
      )}
    </div>
  )
}
