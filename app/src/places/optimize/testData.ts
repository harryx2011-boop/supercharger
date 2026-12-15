// Test-only data: a list shaped like the real catalog (209 tweaks, 17 of them high risk and
// expert, the category counts of the comp). Only *.test.* files import this.
import type { Tweak } from "@/features/tweaks/queue"
import type { Listing, Setting } from "@/features/customize/customize"

const PER_CATEGORY: [string, number][] = [
  ["Gaming", 20], ["Latency", 18], ["Power", 20], ["Windows", 52], ["Privacy", 71], ["Network", 15], ["AI/CUDA", 13],
]
const HIGH = 17

export function catalog(): Tweak[] {
  const out: Tweak[] = []
  for (const [category, n] of PER_CATEGORY) {
    for (let i = 0; i < n; i++) {
      const k = out.length
      const high = k % 12 === 0 && k / 12 < HIGH
      const risk: Tweak["risk"] = high ? "high" : k % 5 < 3 ? "low" : "medium"
      out.push({
        id: `t${k}`, name: `${category} tweak ${i}`, category, what: `Changes setting ${k} of ${category}.`,
        evidence: k % 4 === 0 ? "unproven" : "proven", risk, source: "https://github.com/ChrisTitusTech/winutil",
        costs: [], expert: high, needsAdmin: true, needsReboot: false, state: "off",
        steps: [{ kind: "registry", target: "HKCU\\Software\\Test", name: `Value${k}`, from: "1", to: "0" }],
      })
    }
  }
  return out
}

export const HIGH_COUNT = HIGH

export const setting = (id: string, extra: Partial<Setting> = {}): Setting => ({
  id, label: `Setting ${id}`, hint: `Hint for ${id}.`, group: "Desktop", kind: "toggle",
  options: [{ id: "on", label: "On" }, { id: "off", label: "Off" }], state: "off", error: null, needsAdmin: false, restartExplorer: false, ...extra,
})

export const listing = (settings: Setting[]): Listing => ({ groups: ["Desktop"], settings })
