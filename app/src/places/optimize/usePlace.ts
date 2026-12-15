import { useCallback, useState } from "react"
import { sampleListing, sections, type Listing } from "@/features/customize/customize"
import { sampleHistory, sampleTweaks } from "@/features/tweaks/api"
import type { Batch, Tweak } from "@/features/tweaks/queue"
import { hasData, useCall } from "@/lib/api/call"
import { navNow } from "@/lib/nav"
import { useMedia } from "@/lib/use-media"
import { useOdSync } from "@/lib/use-od-sync"
import { effectiveRisk, readExpert, tabsFor, writeExpert, ALL_TAB, CATEGORY_TABS, HISTORY_TAB, SETTINGS_TAB, type RiskPick } from "./filter"
import { useApply } from "./useApply"

const MEASURE_KEY = "sc.measure"
const store = () => (typeof window === "undefined" ? null : window.localStorage)
const NO_TWEAKS: Tweak[] = []

export function usePlace(section: string | undefined) {
  const list = useCall<Tweak[]>("tweaks_list", {}, sampleTweaks)
  const history = useCall<Batch[]>("tweaks_history", {}, sampleHistory)
  const settings = useCall<Listing>("settings_list", {}, sampleListing)
  const od = useOdSync()
  // Below this the ten tabs wrap onto two lines; the divider is only drawn where they fit on one.
  const oneLine = useMedia("(min-width: 1220px)")

  const [tab, setTab] = useState(section === "customize" ? SETTINGS_TAB : ALL_TAB)
  const [q, setQ] = useState("")
  const [riskPick, setRiskPick] = useState<RiskPick>("any")
  const [expert, setExpert] = useState(() => readExpert(store()))
  const [measure, setMeasure] = useState(() => store()?.getItem(MEASURE_KEY) !== "0")
  const [openId, setOpenId] = useState<string | null>(() => navNow().focus)

  const tweaks = hasData(list.res) ? list.res.data : NO_TWEAKS
  const settingList = hasData(settings.res) ? settings.res.data.settings : []
  const reloadList = list.reload
  const reloadHistory = history.reload
  const reloadSettings = settings.reload
  const reload = useCallback(() => Promise.all([reloadList(), reloadHistory(), reloadSettings()]), [reloadList, reloadHistory, reloadSettings])
  const apply = useApply({ tweaks, settings: settingList, reload, measure })

  const risk = effectiveRisk(riskPick, expert)
  const filters = { tab, q, risk, expert }
  const settingsShown = hasData(settings.res) ? sections(settings.res.data, q).reduce((n, g) => n + g.rows.length, 0) : undefined
  const tabs = tabsFor(hasData(list.res) ? tweaks : null, filters, settingsShown, oneLine)
  const names = new Map(tweaks.map((t) => [t.id, t.name]))
  const label = CATEGORY_TABS.find((c) => c.id === tab)?.label ?? "All"

  const pick = (id: string) => {
    setTab(id)
    setOpenId(null)
  }
  const flipExpert = (on: boolean) => {
    setExpert(on)
    writeExpert(store(), on)
  }
  const flipMeasure = (on: boolean) => {
    setMeasure(on)
    store()?.setItem(MEASURE_KEY, on ? "1" : "0")
  }
  const seeHistory = () => {
    apply.dismiss()
    pick(HISTORY_TAB)
  }

  return {
    list, history, settings, od, apply,
    tab, tabs, pick, q, setQ, setRiskPick, risk, expert, flipExpert, measure, flipMeasure,
    openId, setOpenId, tweaks, settingList, filters, names, label, seeHistory,
  }
}
