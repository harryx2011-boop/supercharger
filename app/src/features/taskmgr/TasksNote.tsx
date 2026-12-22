// The status line under the Scheduled tasks toolbar. After a delete it is the Undo toast: it
// offers Undo for UNDO_MS with a thin bar running down, then goes away.
import { useEffect, useRef, useState } from "react"
import { ArrowCounterClockwise } from "@phosphor-icons/react"
import { Button } from "@/components/ui/button"
import { UNDO_MS, type Note } from "./tasks"

type Props = { note: Note; onUndo: (undo: NonNullable<Note["undo"]>) => void; onExpire: () => void }

export function TasksNote({ note, onUndo, onExpire }: Props) {
  const { undo } = note
  const [running, setRunning] = useState(false)
  const expire = useRef(onExpire)
  expire.current = onExpire

  useEffect(() => {
    if (!undo) return
    const frame = requestAnimationFrame(() => setRunning(true))
    const timer = setTimeout(() => expire.current(), UNDO_MS)
    return () => (cancelAnimationFrame(frame), clearTimeout(timer))
  }, [undo])

  return (
    <div role="status" data-undo-ms={undo ? UNDO_MS : undefined} className="relative flex flex-wrap items-center gap-3 overflow-hidden border-b px-4 py-3 text-sm">
      <span className="text-muted-foreground">{note.text}</span>
      {undo && (
        <>
          <Button variant="outline" size="sm" className="ml-auto rounded-full" onClick={() => onUndo(undo)}>
            <ArrowCounterClockwise /> Undo
          </Button>
          <span
            aria-hidden
            className={`absolute inset-x-0 bottom-0 h-0.5 origin-left bg-primary/60 ease-linear motion-reduce:hidden ${running ? "scale-x-0 transition-transform duration-[8000ms]" : "scale-x-100"}`}
          />
        </>
      )}
    </div>
  )
}
