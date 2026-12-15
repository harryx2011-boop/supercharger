import { Fragment, useRef, type KeyboardEvent } from "react"
import { cn } from "@/lib/utils"

type Tab = {
  id: string
  label: string
  /** Shown in mono after the label; leave out for a plain text tab. */
  count?: number
  /** Draws a thin divider before this tab. */
  dividerBefore?: boolean
}

type TabsWithCountProps = {
  tabs: Tab[]
  value: string
  onChange: (id: string) => void
  /** The accessible name of the strip. */
  label: string
  className?: string
}

/** The tab to focus for an arrow, Home or End key; null when the key is not the strip's. Arrows wrap. */
export function tabTarget(key: string, index: number, count: number): number | null {
  if (count <= 0) return null
  switch (key) {
    case "ArrowRight":
      return (index + 1) % count
    case "ArrowLeft":
      return (index - 1 + count) % count
    case "Home":
      return 0
    case "End":
      return count - 1
    default:
      return null
  }
}

/** Text tabs on one hairline, the selected one underlined; a tab stop on the selected tab only, arrows move focus, Enter or Space picks. */
export function TabsWithCount({ tabs, value, onChange, label, className }: TabsWithCountProps) {
  const refs = useRef<(HTMLButtonElement | null)[]>([])
  const selected = tabs.findIndex((t) => t.id === value)
  const stop = selected < 0 ? 0 : selected

  const onKeyDown = (e: KeyboardEvent, index: number) => {
    const next = tabTarget(e.key, index, tabs.length)
    if (next === null) return
    e.preventDefault()
    refs.current[next]?.focus()
  }

  return (
    <div
      role="tablist"
      aria-label={label}
      className={cn("flex gap-6 overflow-x-auto border-b border-border [scrollbar-width:none]", className)}
    >
      {tabs.map((t, i) => (
        <Fragment key={t.id}>
          {t.dividerBefore && <span aria-hidden data-divider className="my-3 w-px bg-line-ctl" />}
          <button
            ref={(el) => {
              refs.current[i] = el
            }}
            type="button"
            role="tab"
            aria-selected={i === selected}
            tabIndex={i === stop ? 0 : -1}
            onClick={() => onChange(t.id)}
            onKeyDown={(e) => onKeyDown(e, i)}
            className={cn(
              "focus-ring -mb-px flex h-10 items-center gap-1.5 border-b-2 text-14 font-medium whitespace-nowrap transition-colors duration-(--dur-fast) ease-(--ease-out)",
              i === selected ? "border-foreground text-foreground" : "border-transparent text-muted-foreground hover:text-foreground",
            )}
          >
            {t.label}
            {t.count !== undefined && <span className="font-mono text-12 tabular-nums text-muted-foreground">{t.count}</span>}
          </button>
        </Fragment>
      ))}
    </div>
  )
}
