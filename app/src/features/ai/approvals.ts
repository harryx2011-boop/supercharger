// The agent approval queue (threat model R12): each request once, removed by id, and a new
// request on screen is not clickable at once, so a double-click cannot allow one the user never read.
import { expired, type Approval } from "./api"

export const ARM_MS = 800

export const enqueue = (q: Approval[], items: Approval[]) => items.reduce((acc, a) => (acc.some((x) => x.id === a.id) ? acc : [...acc, a]), q)

export const dropById = (q: Approval[], id: string, nowMs: number) => q.filter((x) => x.id !== id && !expired(x, nowMs))

export const armed = (shownAt: number, nowMs: number) => nowMs - shownAt >= ARM_MS
