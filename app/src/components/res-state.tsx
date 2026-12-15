// How a panel shows a contract reply that is not live data: the calm "not available yet" for a
// command the backend has not built, the error in plain words, and the Sample marker (plan Q59).
import type { ReactNode } from "react"
import { Hourglass, WarningCircle } from "@phosphor-icons/react"
import { Charging } from "@/components/brand/dot-bolt"
import { EmptyState } from "@/components/ui/empty-state"
import { StatusPill } from "@/components/ui/status-pill"
import type { Res } from "@/lib/api/call"

/** Renders `children(data)` for live or sample data, otherwise the right quiet state. */
export function Resolved<T>({ res, what, children, compact }: { res: Res<T> | null; what: string; children: (data: T) => ReactNode; compact?: boolean }) {
  if (!res) return compact ? <p className="py-6 text-center text-sm text-muted-foreground">Reading…</p> : <Charging label={`Reading ${what}`} />
  if (res.kind === "unbuilt") return <Unavailable what={what} compact={compact} />
  if (res.kind === "error")
    return <EmptyState className={compact ? "border-0 p-4" : undefined} icon={<WarningCircle />} title={`Could not read ${what}`} description={res.message} />
  return <>{children(res.data)}</>
}

export function Unavailable({ what, compact }: { what: string; compact?: boolean }) {
  return (
    <EmptyState
      className={compact ? "border-0 p-4" : undefined}
      icon={<Hourglass />}
      title="Not available yet"
      description={`${what[0].toUpperCase()}${what.slice(1)} arrives with the next Supercharger update.`}
    />
  )
}

/** The panel-corner marker for sample data; nothing for live data. */
export function SampleMark({ res }: { res: { kind: string } | null | undefined }) {
  if (res?.kind !== "sample") return null
  return (
    <StatusPill tone="idle" live={false}>
      Sample data
    </StatusPill>
  )
}
