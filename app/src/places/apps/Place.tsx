import { useEffect, useState } from "react"
import { useNav } from "@/lib/nav"
import { TabsWithCount } from "@/ui/TabsWithCount"
import type { PlaceProps } from "../registry"
import { tabForFocus } from "./proc-columns"
import { RunningSection } from "./RunningSection"
import { ServicesSection } from "./ServicesSection"
import { StartupSection } from "./StartupSection"
import { StoreSection } from "./StoreSection"
import { TasksSection } from "./TasksSection"

export const APPS_TABS = [
  { id: "running", label: "Running" },
  { id: "startup", label: "Startup" },
  { id: "services", label: "Services" },
  { id: "tasks", label: "Scheduled tasks" },
  { id: "store", label: "Store apps" },
]

/** Running apps, startup, services, scheduled tasks and Store apps: five sections behind text tabs; only the open one reads its data. */
export default function Place({ live }: PlaceProps) {
  const nav = useNav()
  const [tab, setTab] = useState(() => tabForFocus(nav.focus) ?? "running")

  useEffect(() => {
    const next = tabForFocus(nav.focus)
    if (next) setTab(next)
  }, [nav.focus, nav.seq])

  return (
    <div className="flex flex-col px-(--gutter) pb-8">
      <TabsWithCount tabs={APPS_TABS} value={tab} onChange={setTab} label="Apps sections" />
      <div role="tabpanel" aria-label={APPS_TABS.find((t) => t.id === tab)?.label}>
        {tab === "running" && <RunningSection live={live} />}
        {tab === "startup" && <StartupSection />}
        {tab === "services" && <ServicesSection />}
        {tab === "tasks" && <TasksSection />}
        {tab === "store" && <StoreSection />}
      </div>
    </div>
  )
}
