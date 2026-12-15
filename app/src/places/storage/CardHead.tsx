// The top of the card: the used-space figure, "of N used", and Rescan. The figure counts to each
// new reading while the scan or a clean is moving it, and is plain text the rest of the time.
import { useRef } from "react"
import { ArrowClockwise } from "@phosphor-icons/react"
import CountUp from "@/components/bits/CountUp"
import { figureOf, totalText } from "@/features/storage/storageCard"
import { Button } from "@/ui/Button"

type Props = {
  /** Bytes shown: the drive's used space, or the bytes found so far while scanning. */
  bytes: number
  total: number
  /** True while a scan or a clean moves the figure and motion is allowed. */
  counting: boolean
  scanning: boolean
  onRescan: () => void
}

export function CardHead({ bytes, total, counting, scanning, onRescan }: Props) {
  const { value, unit, text } = figureOf(bytes, total)
  // A counting spell starts from zero for a scan, and from what the figure showed for a clean.
  const last = useRef(value)
  const was = useRef(false)
  const from = useRef(value)
  if (counting && !was.current) from.current = scanning ? 0 : last.current
  was.current = counting
  last.current = value
  return (
    <div className="flex items-baseline justify-between gap-4">
      <p className="flex min-w-0 items-baseline gap-2.5 whitespace-nowrap">
        <span data-counting={counting || undefined} className="text-56 font-semibold tracking-tight tabular-nums">
          {counting ? <CountUp from={from.current} to={value} decimals={1} duration={0.35} easing="easeOut" trigger="load" suffix={` ${unit}`} /> : text}
        </span>
        <span className="text-20 text-muted-foreground">{totalText(total)}</span>
      </p>
      <Button variant="text" className="-mr-3 shrink-0" disabled={scanning} onClick={onRescan}>
        <ArrowClockwise aria-hidden className="size-4" />
        Rescan
      </Button>
    </div>
  )
}
