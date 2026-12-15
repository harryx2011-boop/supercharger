// What a library card says about a tweak (v0.5 B5): the change line from its first step, and
// whether optimizerDuck set it (only when the sync verdict says so, spec S36-S39).
import type { OdSync } from "@/lib/use-od-sync"
import type { Tweak } from "./queue"

export type ChangeLine = { name: string; from: string; to: string; more: number }

export function changeLine(t: Tweak): ChangeLine | null {
  const [first, ...rest] = t.steps ?? []
  return first ? { name: first.name, from: first.from, to: first.to, more: rest.length } : null
}

export function setByOd(t: Tweak, od: OdSync): boolean {
  return od.enabled && !!t.odKey && od.byKey[t.odKey]?.verdict === "set-by-od"
}
