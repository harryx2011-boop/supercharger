import { useState } from "react"
import { DotsThree } from "@phosphor-icons/react"
import { Sheet, SheetContent, SheetHeader, SheetTitle } from "@/components/ui/sheet"
import { cn } from "@/lib/utils"
import { goTo } from "@/lib/nav"
import { splitBar, TABS, type Tab } from "./tabs"

const ITEM =
  "press flex min-h-11 flex-col items-center justify-center gap-1 text-xs text-muted-foreground [&_svg]:size-[22px]"

function BarItem({ tab, active }: { tab: Tab; active: boolean }) {
  return (
    <button
      type="button"
      className={cn(ITEM, active && "text-foreground [&_svg]:text-primary")}
      aria-current={active ? "page" : undefined}
      onClick={() => goTo(tab.value)}
    >
      <tab.icon />
      {tab.label}
    </button>
  )
}

export function TabBar({ active }: { active: string }) {
  const [open, setOpen] = useState(false)
  const { bar, more, moreActive } = splitBar(TABS, active)
  return (
    <nav
      aria-label="Sections"
      className="fixed inset-x-0 bottom-0 z-40 hidden h-[calc(68px+env(safe-area-inset-bottom,0px))] grid-cols-5 border-t bg-sidebar pb-[env(safe-area-inset-bottom,0px)] max-[760px]:grid"
    >
      {bar.map((t) => (
        <BarItem key={t.value} tab={t} active={t.value === active} />
      ))}
      <button
        type="button"
        className={cn(ITEM, moreActive && "text-foreground [&_svg]:text-primary")}
        aria-haspopup="dialog"
        aria-expanded={open}
        onClick={() => setOpen(true)}
      >
        <DotsThree />
        More
      </button>
      <Sheet open={open} onOpenChange={setOpen}>
        <SheetContent side="bottom" className="gap-0 pb-[env(safe-area-inset-bottom,0px)]">
          <SheetHeader>
            <SheetTitle>More sections</SheetTitle>
          </SheetHeader>
          <ul className="grid grid-cols-3 gap-1 px-4 pb-4">
            {more.map((t) => (
              <li key={t.value}>
                <button
                  type="button"
                  className={cn(
                    "press flex min-h-16 w-full flex-col items-center justify-center gap-1.5 rounded-lg text-sm text-muted-foreground [&_svg]:size-6",
                    t.value === active && "bg-secondary text-foreground [&_svg]:text-primary",
                  )}
                  aria-current={t.value === active ? "page" : undefined}
                  onClick={() => {
                    goTo(t.value)
                    setOpen(false)
                  }}
                >
                  <t.icon />
                  {t.label}
                </button>
              </li>
            ))}
          </ul>
        </SheetContent>
      </Sheet>
    </nav>
  )
}
