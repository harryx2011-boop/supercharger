// App shell, direction A (plan Q60): icon-rail sidebar, page header with the live/sample
// status, and the active tab's screen from the registry.
import { useEffect } from "react"
import { Charging, DotBolt } from "@/components/brand/dot-bolt"
import { IconButton } from "@/components/ui/icon-button"
import { StatusPill } from "@/components/ui/status-pill"
import { cn } from "@/lib/utils"
import { useLive } from "@/lib/use-live"
import { goTo, listenNav, readNav, useTab } from "@/lib/nav"
import { DEFAULT_TAB, TABS } from "./tabs"
import { TabBar } from "./TabBar"

const IDS = TABS.map((t) => t.value)

export function Shell() {
  const live = useLive()
  // `?tab=<value>&focus=<item>` opens a tab and an item directly (deep links, screenshots).
  const tab = useTab(() => readNav(window.location.search, IDS, DEFAULT_TAB))
  useEffect(() => {
    const stop = listenNav(IDS)
    return () => void stop.then((f) => f())
  }, [])
  const active = TABS.find((t) => t.value === tab) ?? TABS[0]
  const Screen = active.screen

  return (
    <div className="flex h-full">
      <nav aria-label="Sections" className="flex w-16 shrink-0 flex-col items-center gap-1 border-r bg-sidebar py-4 max-[760px]:hidden">
        <DotBolt size={34} title="Supercharger" className="mb-5" />
        {TABS.map((t) => (
          <IconButton
            key={t.value}
            label={t.label}
            side="right"
            icon={<t.icon />}
            aria-current={tab === t.value ? "page" : undefined}
            variant={tab === t.value ? "secondary" : "ghost"}
            className={cn("rounded-full [&_svg]:size-5", tab === t.value && "text-primary")}
            onClick={() => goTo(t.value)}
          />
        ))}
      </nav>

      <main className="min-w-0 flex-1 overflow-auto p-8 max-[760px]:px-4 max-[760px]:pt-6 max-[760px]:pb-28">
        <div className="mx-auto flex max-w-7xl flex-col gap-6">
          <header className="flex flex-wrap items-center gap-3">
            <h1 className="text-xl font-semibold tracking-tight">{active.label}</h1>
            {live.snap && (
              <StatusPill tone={live.snap.source === "live" ? "ok" : "idle"} live={live.snap.source === "live"}>
                {live.snap.source === "live" ? "Live" : "Sample data"}
              </StatusPill>
            )}
            {live.error && <StatusPill tone="error" live={false}>{live.error}</StatusPill>}
          </header>
          {live.snap ? <Screen live={live} /> : <Charging />}
        </div>
      </main>
      <TabBar active={active.value} />
    </div>
  )
}
