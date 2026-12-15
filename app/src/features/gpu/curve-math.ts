// Voltage/frequency curve edits, kept pure so the editor and the service apply the same math.
export type CurvePoint = { uv: number; khz: number; deltaKhz: number }
export type CurveLimits = { binKhz: number; minDeltaKhz: number; maxDeltaKhz: number }

const clamp = (v: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, v))

/** `p` with offset `delta`, snapped to the driver's bin and clamped to the offset range. */
function withDelta(p: CurvePoint, delta: number, l: CurveLimits): CurvePoint {
  const d = clamp(Math.round(delta / l.binKhz) * l.binKhz, l.minDeltaKhz, l.maxDeltaKhz)
  return { uv: p.uv, khz: p.khz - p.deltaKhz + d, deltaKhz: d }
}

/** Moves one point by `byKhz`. Point 0 is the anchor the service never writes, so it stays put. */
export function dragPoint(curve: CurvePoint[], index: number, byKhz: number, l: CurveLimits) {
  if (index === 0) return curve
  return curve.map((p, i) => (i === index ? withDelta(p, p.deltaKhz + byKhz, l) : p))
}

/** Undervolt cap: every point above `uv` runs at (about) the frequency of the point at `uv`,
 *  snapped and clamped the way the service writes it, so the preview matches the card. */
export function capAt(curve: CurvePoint[], uv: number, l: CurveLimits) {
  const anchor = [...curve].reverse().find((p) => p.uv <= uv)
  if (!anchor) return curve
  return curve.map((p) => (p.uv <= uv ? p : withDelta(p, anchor.khz - (p.khz - p.deltaKhz), l)))
}
