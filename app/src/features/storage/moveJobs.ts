// Big-folder moves live here, not in the panel: a tab switch unmounts it, and a move still
// running must keep its progress row, its done note and its guard against a second move of
// the same folder (the backend has no per-folder guard; UI review #7).
import type { MoveProgress } from "./big"

type State = { jobs: Record<string, MoveProgress>; note: string | null }

let state: State = { jobs: {}, note: null }
const subs = new Set<() => void>()

function set(next: State) {
  state = next
  subs.forEach((f) => f())
}

export const moveJobs = {
  get: () => state,
  subscribe(f: () => void) {
    subs.add(f)
    return () => void subs.delete(f)
  },
  /** False while this folder is already moving; otherwise marks it running at once. */
  tryStart(id: string) {
    const j = state.jobs[id]
    if (j && !j.done) return false
    set({ jobs: { ...state.jobs, [id]: { done: false, bytes: 0 } as MoveProgress }, note: null })
    return true
  },
  progress(id: string, p: MoveProgress, note?: string) {
    set({ jobs: { ...state.jobs, [id]: p }, note: note ?? state.note })
  },
  note: (note: string | null) => set({ ...state, note }),
}
