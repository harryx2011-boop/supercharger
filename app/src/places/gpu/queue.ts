// What waits for the one Apply bar of the GPU place: power and clocks, the fan, the voltage curve.
// Pure, so the rules are tested alone. `set_gpu` carries only the values Harry touched.
import { fanAction, gpuAction, type ApplyAction, type FanPoint } from "@/features/gpu/apply"

export type FanEdit = { auto: boolean; points: FanPoint[] }
/** null = untouched. `curve` holds [voltage uV, delta kHz] for the points that differ from the card's own curve. */
export type Edits = { power: number | null; core: number | null; mem: number | null; fan: FanEdit | null; curve: [number, number][] | null }

export const emptyEdits: Edits = { power: null, core: null, mem: null, fan: null, curve: null }

const signed = (v: number) => (v > 0 ? `+${v}` : `${v}`)

/** One name per waiting change, in the order they apply. */
export function waiting(e: Edits): string[] {
  return [
    e.power !== null && `Power limit ${e.power} W`,
    e.core !== null && `Core clock ${signed(e.core)} MHz`,
    e.mem !== null && `Memory clock ${signed(e.mem)} MHz`,
    e.fan && (e.fan.auto ? "Fan automatic" : "Fan curve"),
    e.curve && "Voltage curve",
  ].filter((x): x is string => !!x)
}

export const barText = (n: number) => (n === 0 ? "" : n === 1 ? "1 change waiting." : `${n} changes waiting.`)

/** The elevated writes to run, in order: power and clocks together, then the fan, then the curve. */
export function actionsFor(e: Edits): ApplyAction[] {
  const out: ApplyAction[] = []
  const gpu = gpuAction({ powerLimitW: e.power, coreOffsetMhz: e.core, memOffsetMhz: e.mem })
  if (gpu) out.push(gpu)
  if (e.fan) out.push(fanAction(e.fan.points, e.fan.auto))
  if (e.curve) out.push({ kind: "set_curve", deltas: e.curve })
  return out
}

/** The edits left after `a` was written: only the parts it covered are cleared. */
export function afterApplied(e: Edits, a: ApplyAction): Edits {
  switch (a.kind) {
    case "set_gpu":
      return { ...e, power: a.powerLimitW !== undefined ? null : e.power, core: a.coreOffsetMhz !== undefined ? null : e.core, mem: a.memOffsetMhz !== undefined ? null : e.mem }
    case "set_fan":
      return { ...e, fan: null }
    case "set_curve":
      return { ...e, curve: null }
    case "reset":
      return emptyEdits
  }
}

/** The fan edit for a toggle or a point change; the card's own automatic mode is no change. */
export const fanEdit = (auto: boolean, points: FanPoint[], cardAuto: boolean): FanEdit | null => (auto && cardAuto ? null : { auto, points })
