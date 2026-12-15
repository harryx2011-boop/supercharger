import type { ComponentProps } from "react"
import { cn } from "@/lib/utils"

type ButtonProps = ComponentProps<"button"> & {
  /** action: the one yellow button of a screen. outline: the default. text: no border, for the quiet choice (Discard). */
  variant?: "action" | "outline" | "text"
}

const VARIANTS = {
  action: "bg-primary px-4 text-primary-foreground hover:bg-yellow-hi",
  outline: "border border-line-ctl px-4 text-foreground hover:bg-hover-hi",
  text: "px-3 text-muted-foreground hover:text-foreground",
} as const

/** The Ledger button: 36 px high, 4 px corners, a press scale and a keyboard focus ring. */
export function Button({ variant = "outline", type = "button", className, ...props }: ButtonProps) {
  return (
    <button
      type={type}
      className={cn(
        "press focus-ring inline-flex h-9 shrink-0 items-center justify-center gap-1 rounded-sm text-14 font-semibold whitespace-nowrap transition-[transform,color,background-color] duration-(--dur-fast) ease-(--ease-out) disabled:cursor-not-allowed disabled:opacity-50",
        VARIANTS[variant],
        className,
      )}
      {...props}
    />
  )
}
