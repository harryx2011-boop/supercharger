// Pure geometry for the thermostat dial: a value range laid on an arc centred at 12 o'clock.
export type DialRange = { min: number; max: number; step: number; sweep: number }

const clamp = (v: number, r: DialRange) => Math.min(r.max, Math.max(r.min, v))
const snap = (v: number, r: DialRange) => clamp(r.min + Math.round((v - r.min) / r.step) * r.step, r)

/** Degrees from 12 o'clock, negative to the left. */
export function valueToAngle(value: number, r: DialRange) {
  return ((clamp(value, r) - r.min) / (r.max - r.min) - 0.5) * r.sweep
}

export function angleToValue(angle: number, r: DialRange) {
  const t = angle / r.sweep + 0.5
  return snap(r.min + t * (r.max - r.min), r)
}

/** Angle of a pointer at (dx, dy) from the dial centre, screen axes (y down). */
export function pointerAngle(dx: number, dy: number) {
  return (Math.atan2(dx, -dy) * 180) / Math.PI
}

const UP = new Set(["ArrowUp", "ArrowRight"])
const DOWN = new Set(["ArrowDown", "ArrowLeft"])

export function keyStep(value: number, key: string, r: DialRange) {
  if (UP.has(key)) return clamp(value + r.step, r)
  if (DOWN.has(key)) return clamp(value - r.step, r)
  return value
}
