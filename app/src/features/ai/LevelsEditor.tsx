// What the built-in AI may do, per area (AI plan Q43, plan 2026-11-09-v0.3 `levels_get` /
// `levels_set`). Raising or lowering a level asks Windows for permission, so the AI cannot raise
// its own; Expert changes always ask Windows first, whatever the level.
import { useState } from "react"
import { Focusable } from "@/components/focusable"
import { Resolved, SampleMark } from "@/components/res-state"
import { Panel } from "@/components/ui/panel"
import { Segmented } from "@/components/ui/segmented"
import { call, useCall } from "@/lib/api/call"
import { sampleLevels, type Levels, type Ok } from "./api"
import { AREAS, LEVEL_LABEL, LEVELS, ordered, type Level } from "./levels"

/** The areas whose tools go past Watch. */
const EDITABLE = ["memory", "storage", "cpu", "tweaks"]

export function LevelsEditor() {
  const lv = useCall<Levels>("levels_get", {}, sampleLevels)
  const [pending, setPending] = useState<string | null>(null)
  const [msg, setMsg] = useState<string | null>(null)

  async function set(area: string, level: Level) {
    setPending(area)
    setMsg(null)
    const r = await call<Ok>("levels_set", { area, level }, () => ({ ok: true }))
    setPending(null)
    if ((r.kind === "live" || r.kind === "sample") && !r.data.ok) setMsg(r.data.message ?? "The level did not change.")
    else if (r.kind === "error") setMsg(r.message)
    void lv.reload()
  }

  return (
    <Focusable id="levels">
      <Panel title="What the AI May Do" description="Watch reads. Clean runs safe cleanups. Tune makes safe tweaks and asks you first." action={<SampleMark res={lv.res} />}>
        <Resolved res={lv.res} what="the AI levels" compact>
          {(l) => (
            <div className="flex flex-col gap-4">
              {!l.service && <p className="text-xs text-muted-foreground">The Supercharge service is not answering, so every area stays at Watch.</p>}
              {ordered(l.levels)
                .filter((r) => EDITABLE.includes(r.area))
                .map((r) => {
                  const a = AREAS.find((x) => x.id === r.area)!
                  return (
                    <div key={r.area} className="flex items-center justify-between gap-3">
                      <div className="min-w-0">
                        <p className="text-sm">{a.label}</p>
                        <p className="text-xs text-muted-foreground">{pending === r.area ? "Confirm in the permission prompt…" : a.detail}</p>
                      </div>
                      <Segmented size="sm" aria-label={`${a.label} AI level`} value={r.level} onValueChange={(v) => pending === null && set(r.area, v as Level)} options={LEVELS.map((x) => ({ value: x, label: LEVEL_LABEL[x] }))} />
                    </div>
                  )
                })}
              {msg && <p className="text-xs text-destructive">{msg}</p>}
              <p className="text-xs text-muted-foreground">Each change asks Windows for permission. Expert changes always ask Windows first, at any level.</p>
            </div>
          )}
        </Resolved>
      </Panel>
    </Focusable>
  )
}
