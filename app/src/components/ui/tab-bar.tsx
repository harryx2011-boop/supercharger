import * as React from "react"
import { motion, useReducedMotion } from "motion/react"

import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs"
import { cn } from "@/lib/utils"

type TabBarItem = { value: string; label: React.ReactNode; badge?: React.ReactNode }

type TabBarProps = Omit<React.ComponentProps<typeof Tabs>, "value" | "onValueChange"> & {
  items: TabBarItem[]
  value: string
  onValueChange: (value: string) => void
  variant?: "underline" | "pill"
}

function TabBar({ items, value, onValueChange, variant = "underline", className, children, ...props }: TabBarProps) {
  const id = React.useId()
  const reduced = useReducedMotion()
  const pill = variant === "pill"
  return (
    <Tabs value={value} onValueChange={onValueChange} data-slot="tab-bar" className={className} {...props}>
      <TabsList
        variant="line"
        // shadcn's line variant sets rounded-none on the list; the pill shape needs the important modifier to win.
        className={cn(pill ? "h-8 gap-0.5 rounded-full! bg-muted p-0.5" : "h-9 w-full justify-start gap-4 border-b p-0")}
      >
        {items.map(item => (
          <TabsTrigger
            key={item.value}
            value={item.value}
            className={cn(
              "relative flex-none after:hidden data-[state=active]:shadow-none",
              pill ? "h-7 rounded-full px-3" : "h-9 rounded-none px-0.5",
            )}
          >
            {item.value === value && (
              <motion.span
                layoutId={`${id}-indicator`}
                transition={reduced ? { duration: 0 } : { type: "spring", bounce: 0.15, duration: 0.35 }}
                className={cn(
                  "absolute",
                  pill
                    ? "inset-0 rounded-full bg-background shadow-sm ring-1 ring-border"
                    : "inset-x-0 -bottom-px h-0.5 rounded-full bg-foreground",
                )}
                aria-hidden
              />
            )}
            <span className="relative z-10 inline-flex items-center gap-1.5">
              {item.label}
              {item.badge}
            </span>
          </TabsTrigger>
        ))}
      </TabsList>
      {children}
    </Tabs>
  )
}

export { TabBar, type TabBarItem }
export { TabsContent as TabBarContent } from "@/components/ui/tabs"
