// The words of an open tweak row, as data: the code box lines, the sentence about turning it off,
// the cost words and the credit. Pure.
import type { Step, Tweak } from "@/features/tweaks/queue"

export type StepLine = { type: "target"; text: string } | { type: "step"; name: string; from: string; to: string }

/** The code box: each target once, then the values changed under it. */
export function stepLines(steps: Step[] | undefined): StepLine[] {
  const out: StepLine[] = []
  let last = ""
  for (const s of steps ?? []) {
    if (s.target !== last) out.push({ type: "target", text: s.target })
    last = s.target
    out.push({ type: "step", name: s.name, from: s.from, to: s.to })
  }
  return out
}

const signOut = (t: Tweak) => t.costs.some((c) => /sign.?out/i.test(c))
const restart = (t: Tweak) => t.needsReboot || t.costs.some((c) => /reboot|restart/i.test(c))

/** What turning it off does, and when the change shows. */
export function undoSentence(t: Tweak): string {
  const when = signOut(t) ? " The change shows after you sign out of Windows and back in." : restart(t) ? " The change shows after you restart Windows." : ""
  return `Turning it off puts the old values back.${when}`
}

/** Costs under the change line: the backend's words, plus a restart when only the flag says so. */
export function costWords(t: Tweak): string[] {
  return t.needsReboot && !t.costs.some((c) => /reboot|restart/i.test(c)) ? [...t.costs, "Needs restart"] : t.costs
}

/** The credit: where the tweak comes from, without the scheme and a trailing slash. */
export function sourceLabel(url: string): string {
  try {
    const u = new URL(url)
    return `${u.host}${u.pathname}`.replace(/\/$/, "")
  } catch {
    return url
  }
}
