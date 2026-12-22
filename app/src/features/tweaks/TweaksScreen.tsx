// Tweaks library (plan Q66-Q70, Q86, Q88): categories, search, Safe/Expert chips; toggles queue
// changes, the review sums them up, one Apply runs the batch behind one UAC prompt, with a
// before/after measurement and a dated, undoable history.
import { useState } from "react"
import { Lightning } from "@phosphor-icons/react"
import { BeforeAfterPanel } from "@/components/before-after-panel"
import { Resolved, SampleMark } from "@/components/res-state"
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@/components/ui/alert-dialog"
import { Button } from "@/components/ui/button"
import { CountPill } from "@/components/ui/count-pill"
import { FilterPill, FilterPillGroup } from "@/components/ui/filter-pill"
import { SearchField } from "@/components/ui/search-field"
import { TabBar } from "@/components/ui/tab-bar"
import { useCall, type Res } from "@/lib/api/call"
import { useBeforeAfter } from "@/lib/use-before-after"
import { latestSnap } from "@/lib/use-live"
import { exclusive } from "@/features/gpu/apply"
import { sampleHistory, sampleTweaks, tweaksApply, tweaksUndoAll } from "./api"
import { HistoryPanel } from "./HistoryPanel"
import { batchOf, CATEGORIES, filterTweaks, review, toggle, undoQueue, type ApplyReply, type Batch, type Queue, type Tweak } from "./queue"
import { failText } from "@/lib/api/reply"
import { ReviewDialog } from "./ReviewDialog"
import { LibraryGrid } from "./LibraryGrid"

/** One line for an apply reply: what landed, what did not and why. */
function replyText(r: Res<ApplyReply>): { ok: boolean; text: string } {
  if (r.kind === "unbuilt") return { ok: false, text: "Applying tweaks is not available yet." }
  if (r.kind === "error") return { ok: false, text: failText(r.message, "Windows refused the change.") }
  const d = r.data
  const failed = d.failed.map((f) => `${f.id} (${f.message})`).join(", ")
  const text = [`${d.applied.length} applied`, failed && `not applied: ${failed}`, d.message].filter(Boolean).join(". ")
  return { ok: d.ok || d.applied.length > 0, text }
}

export function TweaksScreen() {
  const list = useCall<Tweak[]>("tweaks_list", {}, sampleTweaks)
  const history = useCall<Batch[]>("tweaks_history", {}, sampleHistory)
  const [queue, setQueue] = useState<Queue>(new Map())
  const [category, setCategory] = useState("all")
  const [q, setQ] = useState("")
  const [safe, setSafe] = useState(true)
  const [expert, setExpert] = useState(false)
  const [askExpert, setAskExpert] = useState(false)
  const [reviewing, setReviewing] = useState(false)
  const [undo, setUndo] = useState<Queue | null>(null)
  const [busy, setBusy] = useState(false)
  const [note, setNote] = useState<string | null>(null)
  const ba = useBeforeAfter(latestSnap)

  async function send(change: () => Promise<Res<ApplyReply>>, measure: boolean) {
    setBusy(true)
    setNote(null)
    const step = () => exclusive(async () => replyText(await change()))
    const r = measure ? await ba.run(step) : await step()
    if (!measure) setNote(r.text ?? null)
    await Promise.all([list.reload(), history.reload()])
    setBusy(false)
    return r
  }
  const closeReview = () => (setReviewing(false), setUndo(null))
  const applyQueue = async (measure: boolean) => {
    const b = batchOf(undo ?? queue)
    const fromQueue = !undo
    closeReview()
    const r = await send(() => tweaksApply(b.on, b.off), measure)
    if (fromQueue && r.ok) setQueue(new Map())
  }

  return (
    <div className="flex flex-col gap-6">
      <Resolved res={list.res} what="the tweaks library">
        {(all) => {
          const sum = review(undo ?? queue, all)
          const shown = filterTweaks(all, { category, q, expert }).filter((t) => safe || t.expert)
          const onCount = all.filter((t) => t.state === "on").length
          const names = new Map(all.map((t) => [t.id, t.name]))
          return (
            <>
              <div className="flex flex-wrap items-center gap-3">
                <TabBar
                  variant="pill"
                  value={category}
                  onValueChange={setCategory}
                  items={[{ value: "all", label: "All" }, ...CATEGORIES.map((c) => ({ value: c, label: c }))]}
                />
                <SearchField value={q} onValueChange={setQ} placeholder="Search tweaks" className="w-64" />
                <FilterPillGroup aria-label="Risk">
                  <FilterPill pressed={safe} onPressedChange={(v) => (v || expert) && setSafe(v)}>Safe</FilterPill>
                  <FilterPill pressed={expert} onPressedChange={(v) => (v ? setAskExpert(true) : (setExpert(false), setSafe(true)))}>Expert</FilterPill>
                </FilterPillGroup>
              </div>

              <LibraryGrid
                title={`${onCount} of ${all.length} tweaks on`}
                mark={<SampleMark res={list.res} />}
                shown={shown}
                queue={queue}
                onToggle={(t, on) => setQueue((qq) => toggle(qq, t, on))}
              />

              {queue.size > 0 && (
                <div className="sticky bottom-4 z-10 max-[760px]:bottom-[calc(68px+1rem+env(safe-area-inset-bottom,0px))] flex flex-wrap items-center gap-3 rounded-full border bg-popover/95 py-2 pr-2 pl-5 shadow-lg backdrop-blur">
                  <CountPill count={queue.size} variant="default" />
                  <span className="text-sm">
                    change{queue.size === 1 ? "" : "s"} queued{sum.reboot ? ` · ${sum.reboot} need a restart` : ""}
                  </span>
                  <Button variant="ghost" className="ml-auto rounded-full" onClick={() => setQueue(new Map())}>Clear</Button>
                  <Button className="rounded-full" disabled={busy} onClick={() => setReviewing(true)}>
                    <Lightning /> Review and apply
                  </Button>
                </div>
              )}
              {note && <p className="text-sm text-muted-foreground" role="status">{note}</p>}
              <BeforeAfterPanel state={ba.state} title="This batch, before and after" />
              <HistoryPanel
                res={history.res}
                names={names}
                busy={busy}
                onUndo={(id, wasOn) => {
                  const u = undoQueue(all, id, wasOn)
                  if (u.size) setUndo(u)
                  else setNote("That change is already undone.")
                }}
                onUndoAll={() => send(tweaksUndoAll, false)}
              />
              <ReviewDialog open={reviewing || !!undo} onOpenChange={(v) => (v ? setReviewing(true) : closeReview())} summary={sum} onApply={applyQueue} />
            </>
          )
        }}
      </Resolved>

      <AlertDialog open={askExpert} onOpenChange={setAskExpert}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>Show Expert tweaks?</AlertDialogTitle>
            <AlertDialogDescription>
              Expert tweaks trade security or stability for speed, for example turning off memory integrity. They are never part of a preset, and each one asks again before it applies.
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel className="rounded-full">Keep them hidden</AlertDialogCancel>
            <AlertDialogAction className="rounded-full" onClick={() => setExpert(true)}>Show Expert tweaks</AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </div>
  )
}
