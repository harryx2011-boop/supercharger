import { gb } from "@/components/charts"
import { Notice } from "@/ui/Notice"
import { Section } from "@/ui/Section"
import type { Proc } from "@/lib/live"
import { appRows } from "./memory-rules"

/** Every app that holds memory, biggest first: the name, a bar against the biggest, and the memory at the right edge. */
export function AppMemoryList({ procs }: { procs: Proc[] }) {
  const rows = appRows(procs)
  return (
    <Section title="Apps by memory">
      {rows.length === 0 ? (
        <Notice kind="empty" message="No apps reported yet." />
      ) : (
        rows.map((r) => (
          <div key={r.key} data-app-row className="grid min-h-12 grid-cols-[minmax(0,1fr)_minmax(0,18rem)_5.5rem] items-center gap-x-6 border-b border-border px-3 py-2">
            <span className="truncate text-16" title={r.name}>
              {r.name}
            </span>
            <span aria-hidden className="h-1 overflow-hidden rounded-xs bg-line-hi">
              <span className="block h-full bg-foreground" style={{ width: `${Math.max(2, r.share * 100)}%` }} />
            </span>
            <span className="text-right font-mono text-14 tabular-nums">{gb(r.bytes / 1024 ** 3)}</span>
          </div>
        ))
      )}
    </Section>
  )
}
