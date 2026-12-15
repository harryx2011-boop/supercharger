// The category bar: 64 columns by 8 rows of round dots, one block per category. A lit dot stands
// for a slice of the drive, so a block's width is its bytes and the unlit dots on the right are
// the free space. When bytes leave, the dots that went fall and fade while the blocks after them
// slide left (220 ms, transform and opacity only); under reduced motion the block just shrinks.
import { useEffect, useRef, useState } from "react"
import type { CategoryTotal } from "@/features/storage/api"
import { categoryById } from "@/features/storage/categories"
import { closeUp, layoutBar, type Fall } from "@/features/storage/storageCard"

export const COLS = 64
export const ROWS = 8
const P = 10
const R = 3.4
const FALL_MS = 320

type Props = {
  cats: CategoryTotal[]
  capacity: number
  active: string | null
  onActive: (id: string | null) => void
  /** True while a run is freeing bytes: the columns that leave the bar fall. */
  closing: boolean
  reduced: boolean
}

const cx = (col: number) => col * P + P / 2
const cy = (row: number) => row * P + P / 2

function Dots({ cols, from = 0, color }: { cols: number; from?: number; color: string }) {
  const out = []
  for (let c = 0; c < cols; c++) for (let r = 0; r < ROWS; r++) out.push(<circle key={`${c}-${r}`} cx={cx(from + c)} cy={cy(r)} r={R} fill={color} />)
  return <>{out}</>
}

/** Columns that left the bar: each dot drops a few rows and fades, the columns a little apart. */
function Falling({ fall }: { fall: Fall }) {
  const [go, setGo] = useState(false)
  useEffect(() => {
    const id = requestAnimationFrame(() => setGo(true))
    return () => cancelAnimationFrame(id)
  }, [])
  const color = categoryById.get(fall.id)?.color ?? "currentColor"
  const out = []
  for (let c = 0; c < fall.cols; c++)
    for (let r = 0; r < ROWS; r++)
      out.push(
        <circle
          key={`${c}-${r}`}
          cx={cx(fall.from + c)}
          cy={cy(r)}
          r={R}
          fill={color}
          style={{
            transform: go ? `translateY(${30 + ((c * 7 + r * 3) % 5) * 8}px)` : "none",
            opacity: go ? 0 : 1,
            transition: "transform var(--dur-enter) var(--ease-out), opacity var(--dur-enter) var(--ease-out)",
            transitionDelay: `${(c % 6) * 8}ms`,
          }}
        />,
      )
  return <g aria-hidden>{out}</g>
}

export function DotBar({ cats, capacity, active, onActive, closing, reduced }: Props) {
  const segs = layoutBar(cats, capacity, COLS)
  const prev = useRef(segs)
  const [falls, setFalls] = useState<(Fall & { key: number })[]>([])
  const seq = useRef(0)
  const sig = segs.map((s) => `${s.id}:${s.start}:${s.cols}`).join("|")

  useEffect(() => {
    const gone = closing ? closeUp(prev.current, segs, reduced) : []
    prev.current = segs
    if (!gone.length) return
    const added = gone.map((g) => ({ ...g, key: ++seq.current }))
    setFalls((f) => [...f, ...added])
    const id = setTimeout(() => setFalls((f) => f.filter((x) => !added.some((a) => a.key === x.key))), FALL_MS)
    return () => clearTimeout(id)
    // The layout signature stands for `segs`; it only changes when a block does.
  }, [sig, closing, reduced]) // eslint-disable-line react-hooks/exhaustive-deps

  const used = segs.reduce((a, s) => a + s.cols, 0)
  const free = []
  for (let c = used; c < COLS; c++) for (let r = 0; r < ROWS; r++) free.push(<circle key={`${c}-${r}`} cx={cx(c)} cy={cy(r)} r={R} fill="var(--led-off)" />)

  return (
    <svg viewBox={`0 0 ${COLS * P} ${ROWS * P}`} role="img" aria-label="Space used, by category" className="block w-full overflow-visible" onPointerLeave={() => onActive(null)}>
      <g aria-hidden>{free}</g>
      {segs.map((s) => {
        const color = categoryById.get(s.id)?.color ?? "currentColor"
        const state = active === null ? "on" : active === s.id ? "lit" : "dim"
        return (
          <g
            key={s.id}
            data-cat={s.id}
            data-state={state}
            onPointerEnter={() => onActive(s.id)}
            style={{ transform: `translateX(${s.start * P}px)` }}
            className="transition-[transform,opacity] duration-(--dur-enter) ease-(--ease-out) motion-reduce:transition-none"
            opacity={state === "dim" ? 0.22 : 1}
          >
            <rect width={s.cols * P} height={ROWS * P} rx={R} fill={color} fillOpacity={state === "lit" ? 0.16 : 0.07} stroke={color} strokeOpacity={state === "lit" ? 1 : 0.55} strokeWidth={1} vectorEffect="non-scaling-stroke" />
            <Dots cols={s.cols} color={color} />
          </g>
        )
      })}
      {falls.map((f) => (
        <Falling key={f.key} fall={f} />
      ))}
    </svg>
  )
}
