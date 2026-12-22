// The Faceplate library (v0.5 B5): tweak cards in one ruled rack, with the steps panel docked
// beside them on wide windows (1280 px and up) or in a sheet on narrow ones.
import { useState, type ReactNode } from "react"
import { Sheet, SheetContent, SheetTitle } from "@/components/ui/sheet"
import { navNow } from "@/lib/nav"
import { useMedia } from "@/lib/use-media"
import { useOdSync } from "@/lib/use-od-sync"
import { setByOd } from "./change"
import type { Queue, Tweak } from "./queue"
import { StepsPanel } from "./StepsPanel"
import { TweakCard } from "./TweakCard"

type Props = {
  title: string
  mark: ReactNode
  shown: Tweak[]
  queue: Queue
  onToggle: (t: Tweak, on: boolean) => void
}

export function LibraryGrid({ title, mark, shown, queue, onToggle }: Props) {
  const od = useOdSync()
  const wide = useMedia("(min-width: 1280px)")
  const [picked, setPicked] = useState<string | null>(() => navNow().focus)
  const open = shown.find((t) => t.id === picked) ?? null
  const close = () => setPicked(null)

  return (
    <div className="grid items-start gap-5 min-[1280px]:grid-cols-[minmax(0,1fr)_360px]">
      <section aria-label={title} className="flex min-w-0 flex-col gap-3">
        <header className="flex flex-wrap items-center gap-x-3 gap-y-1">
          <h2 className="module-label">{title}</h2>
          {mark}
          <p className="w-full text-sm text-muted-foreground">Changes wait until you review and apply them together.</p>
        </header>
        {shown.length === 0 ? (
          <p className="rounded-(--radius) border border-rack bg-card px-5 py-8 text-center text-sm text-muted-foreground">
            No tweak matches. Try another category or search.
          </p>
        ) : (
          <div className="overflow-hidden rounded-(--radius) border border-rack bg-card">
            <div className="-mr-px -mb-px grid grid-cols-[repeat(auto-fill,minmax(300px,1fr))]">
            {shown.map((t) => (
              <TweakCard
                key={t.id}
                t={t}
                queued={queue.get(t.id)}
                odSet={setByOd(t, od)}
                selected={t.id === picked}
                onToggle={(on) => onToggle(t, on)}
                onSteps={() => setPicked(t.id === picked ? null : t.id)}
              />
            ))}
            </div>
          </div>
        )}
      </section>

      {wide ? (
        <aside className="sticky top-0 hidden overflow-hidden rounded-(--radius) border border-rack bg-card min-[1280px]:block" aria-label="Steps">
          {open ? (
            <div key={open.id} className="animate-in fade-in-0 slide-in-from-right-2 duration-(--dur-drawer) ease-(--ease-drawer)">
              <StepsPanel t={open} onClose={close} />
            </div>
          ) : (
            <p className="p-5 text-sm text-muted-foreground">Pick Steps on a card to see every value it changes, before and after.</p>
          )}
        </aside>
      ) : (
        <Sheet open={!!open} onOpenChange={(v) => !v && close()}>
          <SheetContent side="right" showCloseButton={false} className="w-full gap-0 overflow-y-auto sm:max-w-md">
            <SheetTitle className="sr-only">Steps</SheetTitle>
            {open && <StepsPanel t={open} onClose={close} />}
          </SheetContent>
        </Sheet>
      )}
    </div>
  )
}
