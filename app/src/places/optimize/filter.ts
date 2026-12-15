// What the Optimize tab strip, search, risk group and Expert switch show. Pure: the lists come in,
// the rows and counts come out. Search, sort and the Expert gate reuse `filterTweaks` (queue.ts).
import { filterTweaks, type Tweak } from "@/features/tweaks/queue"

export type Risk = "low" | "medium" | "high"
export type RiskPick = "any" | Risk
export type Filters = { tab: string; q: string; risk: RiskPick; expert: boolean }
export type TabSpec = { id: string; label: string; count?: number; dividerBefore?: boolean }

export const ALL_TAB = "all"
export const SETTINGS_TAB = "settings"
export const HISTORY_TAB = "history"
export const EXPERT_KEY = "sc.expert"

/** The seven category tabs in the order of the comp; `id` is the backend's category. */
export const CATEGORY_TABS = [
  { id: "Gaming", label: "Gaming" },
  { id: "Latency", label: "Latency" },
  { id: "Power", label: "Power" },
  { id: "Windows", label: "Windows" },
  { id: "Privacy", label: "Privacy" },
  { id: "Network", label: "Network" },
  { id: "AI/CUDA", label: "AI and CUDA" },
]

/** The backend's risk word; when it sent none, a tweak with a known cost is Medium and the rest Low. An Expert tweak is always High. */
export const riskOf = (t: Tweak): Risk => (t.expert ? "high" : (t.risk ?? (t.costs.length ? "medium" : "low")))

/** High-risk tweaks are listed and counted only while Expert is on. */
const listed = (t: Tweak, expert: boolean) => expert || riskOf(t) !== "high"

/** Every tweak that passes search, Expert and risk, in the order of `filterTweaks`; the tab is not applied. */
function passing(list: Tweak[], f: Filters): Tweak[] {
  return filterTweaks(list, { category: ALL_TAB, q: f.q, expert: true }).filter((t) => listed(t, f.expert) && (f.risk === "any" || riskOf(t) === f.risk))
}

/** The rows of the open category tab. */
export const tweakRows = (list: Tweak[], f: Filters): Tweak[] => passing(list, f).filter((t) => f.tab === ALL_TAB || t.category === f.tab)

/** Row count per tab id (`all` and each category) after search, Expert and risk. */
export function tabCounts(list: Tweak[], f: Filters): Record<string, number> {
  const rows = passing(list, f)
  const counts: Record<string, number> = { [ALL_TAB]: rows.length }
  for (const c of CATEGORY_TABS) counts[c.id] = rows.filter((t) => t.category === c.id).length
  return counts
}

/** The tabs for `TabsWithCount`: All, the categories, then Windows settings after a divider, then History with no count. A list that has not loaded yet shows no counts. `divider` is off where the strip wraps, so the rule does not dangle at the end of a line. */
export function tabsFor(list: Tweak[] | null, f: Filters, settingsCount: number | undefined, divider = true): TabSpec[] {
  const counts = list ? tabCounts(list, f) : null
  return [
    { id: ALL_TAB, label: "All", count: counts?.[ALL_TAB] },
    ...CATEGORY_TABS.map((c) => ({ id: c.id, label: c.label, count: counts?.[c.id] })),
    { id: SETTINGS_TAB, label: "Windows settings", count: settingsCount, dividerBefore: divider },
    { id: HISTORY_TAB, label: "History" },
  ]
}

/** How many high-risk tweaks match the search in this tab while Expert hides them; 0 when Expert is on or nothing is typed. */
export function hiddenMatches(list: Tweak[], f: Filters): number {
  if (f.expert || !f.q.trim()) return 0
  return filterTweaks(list, { category: ALL_TAB, q: f.q, expert: true }).filter(
    (t) => !listed(t, false) && (f.tab === ALL_TAB || t.category === f.tab),
  ).length
}

/** The Risk group: High exists only while Expert is on. */
export function riskOptions(expert: boolean): { id: RiskPick; label: string }[] {
  const base: { id: RiskPick; label: string }[] = [
    { id: "any", label: "Any risk" },
    { id: "low", label: "Low" },
    { id: "medium", label: "Medium" },
  ]
  return expert ? [...base, { id: "high", label: "High" }] : base
}

/** A High pick falls back to Any risk once Expert is off. */
export const effectiveRisk = (pick: RiskPick, expert: boolean): RiskPick => (pick === "high" && !expert ? "any" : pick)

export const readExpert = (s: Pick<Storage, "getItem"> | null): boolean => {
  try {
    return s?.getItem(EXPERT_KEY) === "1"
  } catch {
    return false
  }
}

export const writeExpert = (s: Pick<Storage, "setItem"> | null, on: boolean) => {
  try {
    s?.setItem(EXPERT_KEY, on ? "1" : "0")
  } catch {
    // Storage can be blocked; the switch still works for this session.
  }
}

export type EmptyState = { message: string; extra: string | null; clear: "search" | "risk" | null }

/** The words for a tab with no rows: the search text, or the risk pick, and the expert tweaks Expert hides. */
export function emptyState(f: Filters, tabLabel: string, hidden: number): EmptyState {
  if (f.q.trim()) {
    const extra = hidden > 0 ? `${hidden} expert tweak${hidden === 1 ? " matches" : "s match"}. Turn on Expert tweaks to see ${hidden === 1 ? "it" : "them"}.` : null
    return { message: `No tweaks match "${f.q.trim()}".`, extra, clear: "search" }
  }
  const where = f.tab === ALL_TAB ? "" : ` in ${tabLabel}`
  if (f.risk !== "any") return { message: `No ${f.risk}-risk tweaks${where}.`, extra: null, clear: "risk" }
  return { message: `No tweaks${where}.`, extra: null, clear: null }
}
