import { useRef, type ReactNode } from "react"
import { hasData, type Res } from "@/lib/api/call"
import { Notice } from "@/ui/Notice"
import { RowSkeleton } from "@/ui/RowSkeleton"

/** The last good data: a failed or missing refresh keeps what was shown, new data replaces it. */
export function lastGood<T>(prev: T | null, res: Res<T> | null): T | null {
  return hasData(res) ? res.data : prev
}

/** `res` as data that survives a failed refresh. */
export function useKept<T>(res: Res<T> | null): T | null {
  const ref = useRef<T | null>(null)
  ref.current = lastGood(ref.current, res)
  return ref.current
}

const cap = (s: string) => `${s[0].toUpperCase()}${s.slice(1)}`
const plain = (m: string) => m.replace(/^Error: /, "")

type LoadedProps<T> = {
  res: Res<T> | null
  /** What is being read, in words that fit "Could not read ...": "your changes". */
  what: string
  reload: () => void
  /** Skeleton rows while the first read is out. */
  rows?: number
  children: (data: T) => ReactNode
}

/** Loading (ruled skeleton rows), error with Retry, not-built-yet, or the data; the last good data stays on a failed refresh. */
export function Loaded<T>({ res, what, reload, rows = 3, children }: LoadedProps<T>) {
  const data = useKept(res)
  if (data !== null) {
    return (
      <>
        {children(data)}
        {res?.kind === "error" && <Notice kind="error" message={`Could not refresh ${what}: ${plain(res.message)}`} action={{ label: "Retry", onClick: reload }} />}
      </>
    )
  }
  if (!res) return <RowSkeleton count={rows} />
  if (res.kind === "unbuilt") return <Notice kind="empty" message={`${cap(what)} arrives with the next Supercharger update.`} />
  if (res.kind === "error") return <Notice kind="error" message={`Could not read ${what}: ${plain(res.message)}`} action={{ label: "Retry", onClick: reload }} />
  return null
}
