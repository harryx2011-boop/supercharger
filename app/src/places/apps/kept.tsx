import { useRef, type ReactNode } from "react"
import { hasData, type Res } from "@/lib/api/call"
import { Notice } from "@/ui/Notice"
import { RowSkeleton } from "@/ui/RowSkeleton"

export type Kept<T> = { data: T | null; error: string | null; unbuilt: boolean; loading: boolean }

/** The last good data, plus why the newest read failed. A failed refresh never empties a list that already had rows. */
export function keepLast<T>(prev: T | null, res: Res<T> | null): Kept<T> {
  const data = hasData(res) ? res.data : prev
  return {
    data,
    error: res?.kind === "error" ? res.message : null,
    unbuilt: res?.kind === "unbuilt" && data === null,
    loading: res === null && data === null,
  }
}

export function useKept<T>(res: Res<T> | null): Kept<T> {
  const last = useRef<T | null>(null)
  const kept = keepLast(last.current, res)
  last.current = kept.data
  return kept
}

type KeptListProps<T> = {
  kept: Kept<T>
  /** What the list holds, in lower case: "running apps". */
  what: string
  onRetry: () => void
  /** Rows drawn while the first read is still going. */
  skeletonRows?: number
  children: (data: T) => ReactNode
}

/** The four states of a ruled list: loading rows, an update that is not built yet, a failed first read with Retry, and data (with a failed refresh noted above it). */
export function KeptList<T>({ kept, what, onRetry, skeletonRows, children }: KeptListProps<T>) {
  if (kept.loading) return <RowSkeleton count={skeletonRows} />
  if (kept.data === null) {
    if (kept.unbuilt) return <Notice kind="empty" message={`${what[0].toUpperCase()}${what.slice(1)} arrive with the next Supercharger update.`} />
    return <Notice kind="error" message={`Could not read ${what}${kept.error ? `: ${kept.error}` : "."}`} action={{ label: "Retry", onClick: onRetry }} />
  }
  return (
    <>
      {kept.error && <Notice kind="error" message={`Could not refresh ${what}: ${kept.error}`} action={{ label: "Retry", onClick: onRetry }} />}
      {children(kept.data)}
    </>
  )
}
