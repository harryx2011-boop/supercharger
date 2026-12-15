// Plain-word number formats shared by the screens. A missing value reads as a dash, never 0.
const DASH = "—"

/** Bytes per second as KB/s under 1 MB/s, MB/s above. */
export function rate(bps: number | null) {
  if (bps === null || !Number.isFinite(bps)) return DASH
  return bps < 1e6 ? `${Math.round(bps / 1e3)} KB/s` : `${(bps / 1e6).toFixed(1)} MB/s`
}

/** Seconds as "3 d 5 h", or "2 h 7 min" under a day. */
export function duration(s: number | null) {
  if (s === null || !Number.isFinite(s)) return DASH
  const d = Math.floor(s / 86400)
  const h = Math.floor((s % 86400) / 3600)
  return d ? `${d} d ${h} h` : `${h} h ${Math.floor((s % 3600) / 60)} min`
}

/** Bytes as MB under 1 GB, GB to one decimal, TB from 1 TB. */
export function bytes(b: number | null) {
  if (b === null || !Number.isFinite(b)) return DASH
  if (b < 1024 ** 3) return `${Math.round(b / 1024 ** 2)} MB`
  return b < 1024 ** 4 ? `${(b / 1024 ** 3).toFixed(1)} GB` : `${(b / 1024 ** 4).toFixed(1)} TB`
}

/** A number with its unit, or a dash when missing. */
export const num = (v: number | null, unit = "", digits = 0) => (v === null || !Number.isFinite(v) ? DASH : `${v.toFixed(digits)}${unit}`)
