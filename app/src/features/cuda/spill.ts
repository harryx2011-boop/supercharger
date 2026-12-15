// VRAM spill alert (plan Q91): an AI app has run out of video memory and Windows is moving its
// data into slower shared system memory. Rule: dedicated at 92 % or more of the card while
// shared memory rose by 256 MB or more across the recent samples (oldest first).
export type VramSample = { dedicated: number; shared: number }

const FULL = 0.92
const RISE = 256 * 1024 ** 2

export function spillAlert(samples: VramSample[], totalBytes: number) {
  if (samples.length < 2 || totalBytes <= 0) return false
  const last = samples[samples.length - 1]
  return last.dedicated / totalBytes >= FULL && last.shared - samples[0].shared >= RISE
}
