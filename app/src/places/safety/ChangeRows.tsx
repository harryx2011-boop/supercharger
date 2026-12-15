import { Focusable } from "@/components/focusable"
import { canUndo, SOURCE, type Entry } from "@/features/safety/safety"
import { Button } from "@/ui/Button"
import { Notice } from "@/ui/Notice"
import { Row } from "@/ui/Row"
import { when } from "./when"

type ChangeRowsProps = { entries: Entry[]; busy: string | null; onUndo: (e: Entry) => void }

/** Every change Supercharger made, newest first: when, what, and Undo. Names and details come from logs and render as text. */
export function ChangeRows({ entries, busy, onUndo }: ChangeRowsProps) {
  if (!entries.length) return <Notice kind="empty" message="Supercharger has not changed anything yet." />
  return (
    <ol>
      {entries.map((e) => (
        <li key={e.id}>
          <Focusable id={e.id} className="rounded-none">
            <Row
              title={<span className="block truncate">{e.title}</span>}
              sentence={
                <span className="block truncate">
                  {SOURCE[e.source]} · {e.detail}
                </span>
              }
              columns={[{ width: 160, children: <time className="font-mono tabular text-14 text-muted-foreground">{when(e.t)}</time> }]}
              disabled={e.undone}
              control={
                <div className="flex w-20 justify-end">
                  {e.undone ? (
                    <span className="text-14 text-muted-foreground">Undone</span>
                  ) : canUndo(e) ? (
                    <Button data-undo-id={e.id} disabled={busy === e.id} onClick={() => onUndo(e)}>
                      Undo
                    </Button>
                  ) : null}
                </div>
              }
            />
          </Focusable>
        </li>
      ))}
    </ol>
  )
}
