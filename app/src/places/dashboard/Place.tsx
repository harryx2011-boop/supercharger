import { useEffect } from "react"
import type { PlaceProps } from "../registry"
import { CulpritsSection } from "./CulpritsSection"
import { HealthSection } from "./HealthSection"
import { HistorySection } from "./history/HistorySection"
import { LevelSection } from "./LevelSection"
import { NowSection } from "./NowSection"
import { ProfileSection } from "./ProfileSection"
import { scrollTarget } from "./dashboard-rules"

/** What is using the PC and what to fix first: hardest-working apps, profile, level, health, the live numbers, then the history at the bottom. */
export default function Place({ live, section }: PlaceProps) {
  const target = scrollTarget(section)

  useEffect(() => {
    if (!target) return
    // The sections above finish their first read first, so wait a beat before measuring.
    const t = setTimeout(() => document.getElementById(target)?.scrollIntoView({ block: "start" }), 300)
    return () => clearTimeout(t)
  }, [target])

  return (
    <div className="flex flex-col gap-10 px-(--gutter) pb-8">
      <CulpritsSection />
      <ProfileSection />
      <LevelSection />
      <HealthSection live={live} />
      <NowSection live={live} />
      <HistorySection live={live} />
    </div>
  )
}
