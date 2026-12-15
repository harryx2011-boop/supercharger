import { describe, expect, it, vi } from "vitest"
import type { ReactElement } from "react"
import { renderToStaticMarkup } from "react-dom/server"
import type { Batch } from "@/features/tweaks/queue"
import type { Res } from "@/lib/api/call"

vi.mock("@tauri-apps/api/core", () => ({ isTauri: () => false, invoke: async () => ({}) }))
vi.mock("@tauri-apps/api/event", () => ({ listen: async () => () => {} }))
vi.mock("@tauri-apps/plugin-opener", () => ({ openUrl: async () => {} }))

const { TabsWithCount } = await import("@/ui/TabsWithCount")
const { EMPTY, queueSetting, queueTweak } = await import("./applyBar")
const { tabsFor } = await import("./filter")
const { HistoryPane } = await import("./HistoryPane")
const { OptimizeBar } = await import("./OptimizeBar")
const { SettingRow } = await import("./SettingRow")
const { Tools } = await import("./Tools")
const { TweakRow } = await import("./TweakRow")
const { TweaksPane } = await import("./TweaksPane")
const { catalog, setting } = await import("./testData")

const all = catalog()
const noop = () => {}
const od = { enabled: false, loading: false, error: null, byKey: {}, unknownKeys: [] }
const filters = { tab: "all", q: "", risk: "any" as const, expert: false }
const live = <T,>(data: T): Res<T> => ({ kind: "live", data })

function pane(over: Partial<Parameters<typeof TweaksPane>[0]> = {}) {
  return {
    res: live(all), reload: noop, filters, tabLabel: "All", queue: new Map<string, boolean>(), openId: null as string | null,
    onOpen: noop, onSwitch: noop, busy: false, od, onClearSearch: noop, onClearRisk: noop, ...over,
  }
}
const html = (el: ReactElement) => renderToStaticMarkup(el)

describe("optimize markup", () => {
  it("S15: a row opens to its registry path, every step, the sentence and the source; closed rows show none of it", () => {
    const t = { ...all[1], costs: ["Needs sign-out"], steps: [
      { kind: "registry" as const, target: "HKCU\\Control Panel\\Keyboard", name: "KeyboardDelay", from: "1", to: "0" },
      { kind: "registry" as const, target: "HKCU\\Control Panel\\Keyboard", name: "KeyboardSpeed", from: "31", to: "31" },
    ] }
    const closed = html(<TweakRow t={t} queued={undefined} expanded={false} onToggle={noop} onSwitch={noop} busy={false} odSet={false} />)
    expect(closed).toContain('aria-expanded="false"')
    expect(closed).not.toContain("data-steps")
    const open = html(<TweakRow t={t} queued={undefined} expanded onToggle={noop} onSwitch={noop} busy={false} odSet={false} />)
    expect(open).toContain('aria-expanded="true"')
    expect(open).toContain("HKCU\\Control Panel\\Keyboard")
    expect(open).toContain("KeyboardDelay")
    expect(open).toContain("KeyboardSpeed")
    expect(open).toContain("The change shows after you sign out of Windows and back in.")
    expect(open).toContain("github.com/ChrisTitusTech/winutil")
  })

  it("S15: only the row whose id is open expands, and a hidden id opens nothing", () => {
    const id = all[2].id
    const one = html(<TweaksPane {...pane({ openId: id })} />)
    expect(one.match(/aria-expanded="true"/g)).toHaveLength(1)
    const none = html(<TweaksPane {...pane({ openId: all.find((t) => t.expert)!.id })} />)
    expect(none).not.toContain('aria-expanded="true"')
  })

  it("the row shows the exact change: old value, new value, and how many more values", () => {
    const t = { ...all[1], steps: [
      { kind: "registry" as const, target: "HKCU\\Control Panel\\Mouse", name: "MouseSpeed", from: "1", to: "0" },
      { kind: "registry" as const, target: "HKCU\\Control Panel\\Mouse", name: "MouseThreshold1", from: "6", to: "0" },
      { kind: "registry" as const, target: "HKCU\\Control Panel\\Mouse", name: "MouseThreshold2", from: "10", to: "0" },
    ] }
    const out = html(<TweakRow t={t} queued={undefined} expanded={false} onToggle={noop} onSwitch={noop} busy={false} odSet={false} />)
    expect(out).toContain("MouseSpeed")
    expect(out).toContain("and 2 more values")
  })

  it("the words On and Off stay beside the switch, and risk is a word", () => {
    const off = html(<TweakRow t={{ ...all[1], state: "off", risk: "low" }} queued={undefined} expanded={false} onToggle={noop} onSwitch={noop} busy={false} odSet={false} />)
    expect(off).toContain(">Off<")
    expect(off).toContain('role="switch"')
    expect(off).toContain(">Low<")
    const on = html(<TweakRow t={{ ...all[1], state: "on", risk: "medium" }} queued={undefined} expanded={false} onToggle={noop} onSwitch={noop} busy={false} odSet={false} />)
    expect(on).toContain(">On<")
    expect(on).toContain(">Medium<")
    const queued = html(<TweakRow t={{ ...all[1], state: "off" }} queued expanded={false} onToggle={noop} onSwitch={noop} busy={false} odSet={false} />)
    expect(queued).toContain(">Will turn on<")
    const unreadable = html(<TweakRow t={{ ...all[1], state: "unknown" }} queued={undefined} expanded={false} onToggle={noop} onSwitch={noop} busy={false} odSet={false} />)
    expect(unreadable).toContain("Can&#x27;t read")
    expect(unreadable).toContain("disabled")
  })

  it("S16: a failed list read shows the reason and Retry, and Retry reads again", () => {
    const reload = vi.fn()
    const el = TweaksPane(pane({ res: { kind: "error", message: "backend is down" }, reload })) as ReactElement<{ action: { label: string; onClick: () => void } }>
    const out = html(el)
    expect(out).toContain("backend is down")
    expect(out).toContain('role="alert"')
    expect(el.props.action.label).toBe("Retry")
    el.props.action.onClick()
    expect(reload).toHaveBeenCalledTimes(1)
  })

  it("loading shows five ruled skeleton rows and no text", () => {
    const out = html(<TweaksPane {...pane({ res: null })} />)
    expect(out.match(/data-skeleton-row/g)).toHaveLength(5)
  })

  it("S12: an empty search reads No tweaks match with the text and a Clear search button", () => {
    const out = html(<TweaksPane {...pane({ filters: { ...filters, q: "zzz" } })} />)
    expect(out).toContain("No tweaks match &quot;zzz&quot;.")
    expect(out).toContain("Clear search")
  })

  it("S23: the tools row has the Expert switch with its On or Off word, and no High before Expert is on", () => {
    const base = { scope: "tweaks", q: "", onQ: noop, tweaks: true, risk: "any" as const, onRisk: noop, onExpert: noop }
    const off = html(<Tools {...base} expert={false} />)
    expect(off).toContain("Expert tweaks")
    expect(off).toContain(">Off<")
    expect(off).not.toContain(">High<")
    const on = html(<Tools {...base} expert />)
    expect(on).toContain(">On<")
    expect(on).toContain(">High<")
    expect(html(<Tools {...base} expert={false} tweaks={false} />)).not.toContain("Expert tweaks")
  })

  it("S24: a setting row is the same row: name, sentence, switch with its word; a menu for more than two options", () => {
    const toggle = html(<SettingRow s={setting("a", { state: "on", restartExplorer: true })} queued={undefined} busy={false} onChange={noop} />)
    expect(toggle).toContain("Setting a")
    expect(toggle).toContain(">On<")
    expect(toggle).toContain('role="switch"')
    expect(toggle).toContain("Restarts Explorer")
    const select = html(
      <SettingRow
        s={setting("b", { kind: "select", state: "always", options: [{ id: "always", label: "Always" }, { id: "never", label: "Never" }] })}
        queued={undefined} busy={false} onChange={noop}
      />,
    )
    expect(select).not.toContain('role="switch"')
    expect(select).toContain("Always")
    const queued = html(<SettingRow s={setting("a")} queued="on" busy={false} onChange={noop} />)
    expect(queued).toContain(">Will turn on<")
  })

  it("S25: History is the last tab and shows no count", () => {
    const strip = html(<TabsWithCount tabs={tabsFor(all, { ...filters, expert: true }, 19)} value="all" onChange={noop} label="Optimize" />)
    const tabs = strip.match(/<button[^>]*role="tab"[\s\S]*?<\/button>/g)!
    expect(tabs[tabs.length - 1]).toContain("History")
    expect(tabs[tabs.length - 1]).not.toContain("font-mono")
    expect(tabs[tabs.length - 2]).toContain("Windows settings")
    expect(tabs[tabs.length - 2]).toContain(">19<")
    expect(strip).toContain(">209<")
  })

  it("S25: the History tab lists each change as a row with Undo, and an empty history says so", () => {
    const batches: Batch[] = [{ batchId: "b1", t: 1_700_000_000, on: [all[0].id], off: [all[1].id], restorePoint: true }]
    const names = new Map(all.map((t) => [t.id, t.name]))
    const out = html(<HistoryPane res={live(batches)} reload={noop} names={names} busy={false} onUndo={noop} onUndoAll={noop} note={null} />)
    expect(out).toContain(all[0].name)
    expect(out).toContain("Turned on")
    expect(out).toContain("Turned off")
    expect(out.match(/>Undo</g)).toHaveLength(2)
    expect(html(<HistoryPane res={live([])} reload={noop} names={names} busy={false} onUndo={noop} onUndoAll={noop} note={null} />)).toContain("Nothing applied yet.")
  })

  it("History records what Windows did: a skipped restore point is not called made", () => {
    const names = new Map(all.map((t) => [t.id, t.name]))
    const row = (restorePoint: Batch["restorePoint"]) =>
      html(<HistoryPane res={live<Batch[]>([{ batchId: "b", t: 1_700_000_000, on: [all[0].id], off: [], restorePoint }])} reload={noop} names={names} busy={false} onUndo={noop} onUndoAll={noop} note={null} />)
    expect(row("created #7")).toContain("restore point made")
    for (const skipped of ["skipped: System Protection is off", "skipped: Windows already made one in the last 24 hours (#6)", "skipped: System Restore error 5"]) {
      const out = row(skipped)
      expect(out).not.toContain("restore point made")
      expect(out).toContain("no restore point")
    }
    expect(row("skipped: System Protection is off")).toContain("System Protection is off")
    expect(row(null)).toContain("no restore point")
  })

  it("S25: the applied bar offers See history, and Undo while its 8 s run", () => {
    const outcome = { applied: { on: [all[0].id], off: [], settings: [] }, failed: [], total: 1, restarts: 0, signOuts: 0, explorer: [] }
    const props = { pending: EMPTY, tweaks: all, measure: true, onMeasure: noop, onDiscard: noop, onApply: noop, onUndo: noop, onHistory: noop, onDismiss: noop, onRestartExplorer: noop }
    const bar = html(<OptimizeBar {...props} phase={{ kind: "done", outcome, undoable: true }} />)
    expect(bar).toContain("Applied 1 change.")
    expect(bar).toContain("See history")
    expect(bar).toContain(">Undo<")
    expect(html(<OptimizeBar {...props} phase={{ kind: "done", outcome, undoable: false }} />)).not.toContain(">Undo<")
  })

  it("S7: the bar reads the count across tabs, with Discard and one yellow Apply", () => {
    const props = { tweaks: all, phase: { kind: "idle" as const }, measure: true, onMeasure: noop, onDiscard: noop, onApply: noop, onUndo: noop, onHistory: noop, onDismiss: noop, onRestartExplorer: noop }
    const pending = queueSetting(queueTweak(queueTweak(EMPTY, all[1], true), all[2], true), setting("s1"), "on")
    const out = html(<OptimizeBar {...props} pending={pending} />)
    expect(out).toContain("3 changes waiting.")
    expect(out).toContain("Discard")
    expect(out).toContain("Apply 3 changes")
    expect(out.match(/bg-primary px-4/g)).toHaveLength(1)
    expect(html(<OptimizeBar {...props} pending={EMPTY} />)).toContain('data-open="false"')
  })

  it("S9: the applying bar lists each change with its stage", () => {
    const stages = [
      { id: "a", name: "First change", state: "done" as const, status: "Done" },
      { id: "b", name: "Second change", state: "active" as const, status: "Applying" },
      { id: "c", name: "Third change", state: "pending" as const, status: "" },
    ]
    const out = html(
      <OptimizeBar pending={EMPTY} tweaks={all} phase={{ kind: "applying", count: 3, stages }} measure onMeasure={noop} onDiscard={noop} onApply={noop} onUndo={noop} onHistory={noop} onDismiss={noop} onRestartExplorer={noop} />,
    )
    expect(out).toContain("Applying 3 changes…")
    expect(out.match(/<li /g)).toHaveLength(3)
    expect(out).toContain('data-state="active"')
    expect(out).toContain("Second change")
  })

  it("S9: while applying the bar reads Applying 2 changes and both buttons are disabled", () => {
    const out = html(
      <OptimizeBar pending={EMPTY} tweaks={all} phase={{ kind: "applying", count: 2 }} measure onMeasure={noop} onDiscard={noop} onApply={noop} onUndo={noop} onHistory={noop} onDismiss={noop} onRestartExplorer={noop} />,
    )
    expect(out).toContain("Applying 2 changes…")
    expect(out.match(/disabled/g)!.length).toBeGreaterThanOrEqual(2)
  })

  it("S11: a failed apply names the row and the reason in the bar", () => {
    const outcome = { applied: { on: [], off: [], settings: [] }, failed: [{ id: "x", name: "Menus open faster", message: "Access is denied." }], total: 1, restarts: 0, signOuts: 0, explorer: [] }
    const out = html(
      <OptimizeBar pending={EMPTY} tweaks={all} phase={{ kind: "done", outcome, undoable: true }} measure onMeasure={noop} onDiscard={noop} onApply={noop} onUndo={noop} onHistory={noop} onDismiss={noop} onRestartExplorer={noop} />,
    )
    expect(out).toContain("1 of 1 did not apply.")
    expect(out).toContain("Menus open faster: Access is denied.")
  })
})
