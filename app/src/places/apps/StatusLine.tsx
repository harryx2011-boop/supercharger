import { useEffect, useRef, useState } from "react"
import { Button } from "@/ui/Button"
import { cn } from "@/lib/utils"

type StatusLineProps = {
  text: string
  /** One button at the right: Undo, "Do it as admin". */
  action?: { label: string; onClick: () => void; disabled?: boolean }
  /** For an Undo: the line leaves after `ms` and a thin bar runs down while it waits. */
  expires?: { ms: number; onExpire: () => void }
  className?: string
}

/** One ruled line that says what just happened, with at most one action; announced politely. */
export function StatusLine({ text, action, expires, className }: StatusLineProps) {
  const [running, setRunning] = useState(false)
  const expire = useRef(expires?.onExpire)
  expire.current = expires?.onExpire
  const ms = expires?.ms

  useEffect(() => {
    if (!ms) return
    const frame = requestAnimationFrame(() => setRunning(true))
    const timer = setTimeout(() => expire.current?.(), ms)
    return () => (cancelAnimationFrame(frame), clearTimeout(timer))
  }, [ms])

  return (
    <div role="status" data-undo-ms={ms} className={cn("relative flex min-h-14 items-center justify-between gap-4 overflow-hidden border-b border-border px-3 py-2 text-14 text-fg-2", className)}>
      <p className="min-w-0">{text}</p>
      {action && (
        <Button disabled={action.disabled} onClick={action.onClick}>
          {action.label}
        </Button>
      )}
      {ms && (
        <span
          aria-hidden
          style={{ transitionDuration: running ? `${ms}ms` : "0ms" }}
          className={cn("absolute inset-x-0 bottom-0 h-0.5 origin-left bg-primary transition-transform ease-linear motion-reduce:hidden", running ? "scale-x-0" : "scale-x-100")}
        />
      )}
    </div>
  )
}
