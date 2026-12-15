// Customize data (plan 2026-11-16-v0.4-optimizerduck, Track C): live two-way Windows settings.
// The list, each change and the Explorer restart are backend calls; in a browser they answer with
// a small sample so the screen has something to show, always marked as sample.
import { call } from "@/lib/api/call"

export type Option = { id: string; label: string }
export type Setting = {
  id: string
  label: string
  hint: string
  group: string
  kind: "toggle" | "select"
  options: Option[]
  /** The option id now, or null when the registry holds something no option names. */
  state: string | null
  /** Why the live read failed, if it did. */
  error: string | null
  needsAdmin: boolean
  restartExplorer: boolean
}
export type Listing = { groups: string[]; settings: Setting[] }
export type Reply = { ok: boolean; state?: string; message?: string }

const onOff: Option[] = [{ id: "on", label: "On" }, { id: "off", label: "Off" }]
const row = (id: string, label: string, hint: string, group: string, extra: Partial<Setting> = {}): Setting => ({
  id, label, hint, group, kind: "toggle", options: onOff, state: "off", error: null, needsAdmin: false, restartExplorer: false, ...extra,
})

const SAMPLE_GROUPS = ["Desktop", "Taskbar", "Explorer", "Gaming", "System"]
const SAMPLE: Setting[] = [
  row("desktop-icons", "Desktop icons", "Shows or hides every icon on the desktop.", "Desktop", { state: "on", restartExplorer: true }),
  row("icon-this-pc", "This PC", "Puts the This PC icon on the desktop.", "Desktop", { restartExplorer: true }),
  row("taskbar-combine", "Combine taskbar buttons", "Whether windows of one app share a single taskbar button.", "Taskbar", {
    kind: "select", state: "always", restartExplorer: true,
    options: [{ id: "always", label: "Always" }, { id: "when-full", label: "When the taskbar is full" }, { id: "never", label: "Never" }],
  }),
  row("taskbar-widgets", "Widgets button", "Shows the Widgets button on the taskbar.", "Taskbar", { state: "on", restartExplorer: true }),
  row("item-checkboxes", "Checkboxes on files and folders", "Adds a tick box to each item so you can select several without Ctrl.", "Explorer"),
  row("background-recording", "Record the last moments of play", "Keeps a short rolling clip in the background so you can save what just happened.", "Gaming"),
  row("clipboard-history", "Clipboard history", "Keeps several copied items, opened with Windows key + V.", "System"),
  row("developer-mode", "Developer Mode", "Lets you install and test apps without a Store license.", "System", { needsAdmin: true }),
]
const sampleState = new Map<string, string>()
export const sampleListing = (): Listing => ({ groups: SAMPLE_GROUPS, settings: SAMPLE.map((s) => ({ ...s, state: sampleState.get(s.id) ?? s.state })) })

export const settingsList = () => call<Listing>("settings_list", {}, sampleListing)
export const setSetting = (id: string, state: string) =>
  call<Reply>("setting_set", { id, state }, () => (sampleState.set(id, state), { ok: true, state, message: "Sample: nothing changed on your PC." }))
export const restartExplorer = () => call<Reply>("explorer_restart", {}, () => ({ ok: true }))

export type Section = { group: string; rows: Setting[] }

/** The settings that match `q` (label, hint or group), in the backend's group order. */
export function sections(l: Listing, q: string): Section[] {
  const s = q.trim().toLowerCase()
  const match = (x: Setting) => !s || `${x.label} ${x.hint} ${x.group}`.toLowerCase().includes(s)
  return l.groups.map((group) => ({ group, rows: l.settings.filter((x) => x.group === group && match(x)) })).filter((x) => x.rows.length > 0)
}

export const optionLabel = (s: Setting, state: string | null) => s.options.find((o) => o.id === state)?.label ?? "Unknown"

/** What the screen remembers between backend replies. */
export type Ui = {
  /** The state a row shows while its change is in flight. */
  asked: Record<string, string>
  errors: Record<string, string>
  /** Settings changed since Explorer last restarted. */
  pending: string[]
}
export const idle: Ui = { asked: {}, errors: {}, pending: [] }

export type Action =
  | { type: "ask"; id: string; state: string }
  | { type: "answer"; setting: Setting; reply: Reply }
  | { type: "restarted" }

const without = <T,>(o: Record<string, T>, k: string) => Object.fromEntries(Object.entries(o).filter(([x]) => x !== k))

/** An optimistic change shows at once; a failed one reverts and says why; a restart clears the bar. */
export function reduce(ui: Ui, a: Action): Ui {
  switch (a.type) {
    case "ask":
      return { ...ui, asked: { ...ui.asked, [a.id]: a.state }, errors: without(ui.errors, a.id) }
    case "answer": {
      const { setting: s, reply } = a
      const asked = without(ui.asked, s.id)
      if (!reply.ok) return { ...ui, asked, errors: { ...ui.errors, [s.id]: reply.message ?? "Windows refused the change." } }
      return { ...ui, asked, pending: s.restartExplorer && !ui.pending.includes(s.id) ? [...ui.pending, s.id] : ui.pending }
    }
    case "restarted":
      return { ...ui, pending: [] }
  }
}
