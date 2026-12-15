// The card's one action as state: nothing, a preview of what it would clear, the run, and how it
// ended. What a run freed is kept per junk item, so the card's categories and the next preview
// both start from the new sizes; a new scan (a new `resetKey`) forgets it, the scan knows better.
import { useEffect, useMemo, useState } from "react"
import type { Junk } from "@/features/storage/api"
import { cleanPaced, runClean, type ClearState } from "@/features/storage/cleanRun"
import { previewItems, SUGGESTIONS, type SuggestionId } from "@/features/storage/storageCard"

export function useClear(junk: Junk[], resetKey: unknown) {
  const [state, setState] = useState<ClearState>({ step: "idle" })
  const [freedItems, setFreedItems] = useState<Record<string, number>>({})
  const [ticked, setTicked] = useState<Set<string>>(new Set())
  const [runItems, setRunItems] = useState<Junk[]>([])

  useEffect(() => {
    setState({ step: "idle" })
    setFreedItems({})
  }, [resetKey])

  const now = useMemo(() => junk.map((j) => ({ ...j, bytes: Math.max(0, j.bytes - (freedItems[j.id] ?? 0)) })), [junk, freedItems])
  const freedByCategory = useMemo(() => {
    const out: Record<string, number> = {}
    for (const id of Object.keys(SUGGESTIONS) as SuggestionId[]) out[id] = SUGGESTIONS[id].junk.reduce((a, j) => a + (freedItems[j] ?? 0), 0)
    return out
  }, [freedItems])

  const open = (id: SuggestionId) => {
    setTicked(new Set(previewItems(id, now).filter((j) => j.bytes > 0).map((j) => j.id)))
    setState({ step: "preview", id })
  }
  const toggle = (id: string) =>
    setTicked((s) => {
      const next = new Set(s)
      if (next.has(id)) next.delete(id)
      else next.add(id)
      return next
    })

  async function run(id: SuggestionId) {
    const items = previewItems(id, now).filter((j) => ticked.has(j.id))
    setRunItems(items)
    const out = await runClean(items, cleanPaced, {
      step: (item, index, of) => setState({ step: "emptying", id, item, index, of }),
      freed: (item, bytes) => setFreedItems((f) => ({ ...f, [item.id]: (f[item.id] ?? 0) + bytes })),
    })
    setState(out.failure ? { step: "failed", message: `Could not clear ${out.failure.item.name}. ${out.failure.message}` } : { step: "done", freed: out.freedBytes })
  }

  return {
    state,
    junk: now,
    ticked,
    /** The items of the run in progress, with the sizes they had when it started. */
    runItems,
    freedByCategory,
    open,
    toggle,
    run,
    close: () => setState({ step: "idle" }),
  }
}
