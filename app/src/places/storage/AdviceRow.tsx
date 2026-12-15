// The card's one piece of advice and its one action. The sentence states the cost before
// anything runs; the button first opens the list of what would go, then states what it frees.
import type { CategoryTotal } from "@/features/storage/api"
import { categoryById } from "@/features/storage/categories"
import type { ClearState } from "@/features/storage/cleanRun"
import { SUGGESTIONS, type SuggestionId } from "@/features/storage/storageCard"
import { bytes } from "@/lib/format"
import { cn } from "@/lib/utils"
import { Button } from "@/ui/Button"

type Props = {
  scanning: boolean
  clear: ClearState
  /** The category the rules suggest clearing, or null when nothing is big enough. */
  pick: CategoryTotal | null
  /** The bytes the ticked items would free. */
  tickedBytes: number
  /** The category's current bytes while a run is moving them. */
  current: (id: string) => number
  onOpen: (id: SuggestionId) => void
  onClose: () => void
  onRun: (id: SuggestionId) => void
}

export function AdviceRow({ scanning, clear, pick, tickedBytes, current, onOpen, onClose, onRun }: Props) {
  if (scanning)
    return (
      <p className="mt-4 flex min-h-13 items-center gap-2.5 border-t border-border pt-4 text-14 text-muted-foreground">
        <span aria-hidden className="dot-charge size-1.5 rounded-full bg-led-on" />
        Looking for things you can clear
      </p>
    )
  const open = clear.step === "preview" || clear.step === "emptying"
  const id: SuggestionId | undefined = open ? clear.id : (pick?.id as SuggestionId | undefined)
  if (!id) return null
  const s = SUGGESTIONS[id]
  const k = categoryById.get(id)!
  const verb = s.action.split(" ")[0]
  return (
    <div className={cn("flex min-h-13 items-center justify-between gap-6", clear.step === "preview" ? "mt-3" : "mt-4 border-t border-border pt-4")}>
      <p className="flex min-w-0 items-center gap-3 text-14">
        <span aria-hidden className="size-2.5 shrink-0 rounded-full" style={{ background: k.color }} />
        <span>{s.line(open ? current(id) : (pick?.bytes ?? 0))}</span>
      </p>
      <div className="flex shrink-0 items-center gap-2">
        {clear.step === "preview" && (
          <Button variant="text" onClick={onClose}>
            Keep them
          </Button>
        )}
        {clear.step === "idle" || clear.step === "done" || clear.step === "failed" ? (
          <Button variant="action" onClick={() => onOpen(id)}>
            {`${s.action}…`}
          </Button>
        ) : (
          <Button variant="action" disabled={clear.step === "emptying" || tickedBytes <= 0} onClick={() => onRun(id)}>
            {clear.step === "emptying" ? "Clearing…" : `${verb} ${bytes(tickedBytes)}`}
          </Button>
        )}
      </div>
    </div>
  )
}
