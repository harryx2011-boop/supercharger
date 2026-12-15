// Thermostat-style dial (plan Q60): a tick ring over a 270 degree arc, lit up to the
// value, with a draggable knob. shadcn has no radial control, so this is hand-built on
// SVG; it is a real ARIA slider (arrow keys, wheel, pointer drag). Math: dial-math.ts.
import { useEffect, useRef } from "react"
import { cn } from "@/lib/utils"
import { angleToValue, keyStep, pointerAngle, valueToAngle, type DialRange } from "./dial-math"

type DialProps = {
  value: number
  onValueChange: (v: number) => void
  min?: number
  max?: number
  step?: number
  size?: number
  label: string
  valueText: string
  surge?: boolean
  disabled?: boolean
  children?: React.ReactNode
}

const SWEEP = 270
const TICKS = 64

export function Dial({ value, onValueChange, min = 0, max = 100, step = 1, size = 300, label, valueText, surge, disabled, children }: DialProps) {
  const range: DialRange = { min, max, step, sweep: SWEEP }
  const ref = useRef<SVGSVGElement>(null)
  const c = size / 2
  const rTick = c - 10
  const at = valueToAngle(value, range)
  const lit = surge ? "var(--surge)" : "var(--primary)"

  // React's onWheel is passive, so it cannot stop the page scrolling under the dial.
  const latest = useRef({ value, onValueChange, range, disabled })
  latest.current = { value, onValueChange, range, disabled }
  useEffect(() => {
    const el = ref.current!
    const onWheel = (e: WheelEvent) => {
      const l = latest.current
      if (l.disabled) return
      e.preventDefault()
      l.onValueChange(keyStep(l.value, e.deltaY < 0 ? "ArrowUp" : "ArrowDown", l.range))
    }
    el.addEventListener("wheel", onWheel, { passive: false })
    return () => el.removeEventListener("wheel", onWheel)
  }, [])

  function fromPointer(e: React.PointerEvent) {
    const box = ref.current!.getBoundingClientRect()
    const a = pointerAngle(e.clientX - box.left - c, e.clientY - box.top - c)
    if (Math.abs(a) > SWEEP / 2 + 25) return // in the bottom gap: hold, so the knob never jumps ends
    onValueChange(angleToValue(a, range))
  }

  const polar = (deg: number, r: number) => {
    const rad = ((deg - 90) * Math.PI) / 180
    return [c + r * Math.cos(rad), c + r * Math.sin(rad)]
  }

  const ticks = Array.from({ length: TICKS + 1 }, (_, i) => {
    const deg = -SWEEP / 2 + (i / TICKS) * SWEEP
    const on = deg <= at + 0.01
    const [x1, y1] = polar(deg, rTick - (on ? 18 : 12))
    const [x2, y2] = polar(deg, rTick)
    return <line key={i} x1={x1} y1={y1} x2={x2} y2={y2} stroke={on ? lit : "var(--muted)"} strokeWidth={2.5} strokeLinecap="round" />
  })
  const [kx, ky] = polar(at, rTick - 30)

  return (
    <div className="relative grid place-items-center" style={{ width: size, height: size }}>
      <svg
        ref={ref}
        width={size}
        height={size}
        role="slider"
        tabIndex={disabled ? -1 : 0}
        aria-label={label}
        aria-valuemin={min}
        aria-valuemax={max}
        aria-valuenow={value}
        aria-valuetext={valueText}
        aria-disabled={disabled}
        className={cn("touch-none rounded-full outline-none focus-visible:ring-4 focus-visible:ring-ring", disabled ? "opacity-50" : "cursor-grab active:cursor-grabbing")}
        onPointerDown={(e) => {
          if (disabled) return
          e.currentTarget.setPointerCapture(e.pointerId)
          fromPointer(e)
        }}
        onPointerMove={(e) => !disabled && e.buttons === 1 && fromPointer(e)}
        onKeyDown={(e) => {
          if (disabled) return
          const next = keyStep(value, e.key, range)
          if (next !== value) {
            e.preventDefault()
            onValueChange(next)
          }
        }}
      >
        <defs>
          <radialGradient id="dial-face" cx="50%" cy="35%" r="70%">
            <stop offset="0%" stopColor="var(--accent)" />
            <stop offset="100%" stopColor="var(--card)" />
          </radialGradient>
        </defs>
        <circle cx={c} cy={c} r={rTick - 26} fill="url(#dial-face)" stroke="var(--border)" />
        {ticks}
        <circle cx={kx} cy={ky} r={7} fill={lit} className="transition-[fill] duration-200" />
      </svg>
      <div className="pointer-events-none absolute inset-0 grid place-items-center text-center">{children}</div>
    </div>
  )
}
