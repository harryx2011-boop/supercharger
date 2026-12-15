// The one-item-at-a-time clean behind the card's action (spec S18): each item is named before it
// runs and its freed bytes reported at once, so the figure and the bar drop as the run goes.
import type { Res } from "@/lib/api/call"
import { clean, type CleanReply, type Junk } from "./api"

export type CleanEvents = {
  step: (item: Junk, index: number, of: number) => void
  freed: (item: Junk, bytes: number) => void
}
export type CleanOutcome = { freedBytes: number; failure?: { item: Junk; message: string } }

export async function runClean(items: Junk[], run: (ids: string[]) => Promise<Res<CleanReply>>, ev: CleanEvents): Promise<CleanOutcome> {
  let freedBytes = 0
  for (const [i, item] of items.entries()) {
    ev.step(item, i, items.length)
    const r = await run([item.id])
    const failure = (message: string) => ({ freedBytes, failure: { item, message } })
    if (r.kind === "unbuilt") return failure("Cleaning is not available yet.")
    if (r.kind === "error") return failure(r.message)
    freedBytes += r.data.freedBytes
    if (r.data.freedBytes > 0) ev.freed(item, r.data.freedBytes)
    if (r.data.failed.length) return failure(r.data.failed[0].message)
  }
  return { freedBytes }
}

const PACE_MS = 350

/** In a browser the sample clean answers at once; this paces it like the sample scan so the run can be watched. */
export async function cleanPaced(ids: string[]): Promise<Res<CleanReply>> {
  const r = await clean(ids)
  if (r.kind === "sample") await new Promise((done) => setTimeout(done, PACE_MS))
  return r
}

/** Where the card's one action is: not started, listing what it would clear, running, finished or stopped. */
export type ClearState =
  | { step: "idle" }
  | { step: "preview"; id: "caches" | "recycleBin" }
  | { step: "emptying"; id: "caches" | "recycleBin"; item: Junk; index: number; of: number }
  | { step: "done"; freed: number }
  | { step: "failed"; message: string }
