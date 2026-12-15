// An item a deep link can point at (`focus` in a `nav` event or `?focus=`): when it is the
// focus it scrolls into view and its edge lights yellow for a moment, then fades.
import { useEffect, useRef, useState, type ReactNode } from "react"
import { useNav } from "@/lib/nav"
import { cn } from "@/lib/utils"

export function Focusable({ id, children, className }: { id: string; children: ReactNode; className?: string }) {
  const nav = useNav()
  const ref = useRef<HTMLDivElement>(null)
  const [lit, setLit] = useState(false)
  const hit = nav.focus === id

  useEffect(() => {
    if (!hit) return
    const still = window.matchMedia("(prefers-reduced-motion: reduce)").matches
    // ponytail: one short wait lets panels above finish their first read; a slower read above can still shift it.
    const s = setTimeout(() => ref.current?.scrollIntoView({ block: "center", behavior: still ? "auto" : "smooth" }), 300)
    setLit(true)
    const t = setTimeout(() => setLit(false), 2400)
    return () => (clearTimeout(s), clearTimeout(t))
  }, [hit, nav.seq])

  return (
    <div
      ref={ref}
      data-focus-id={id}
      data-focused={lit || undefined}
      className={cn("rounded-3xl transition-[box-shadow] duration-700 ease-out data-focused:ring-2 data-focused:ring-primary/70", className)}
    >
      {children}
    </div>
  )
}
