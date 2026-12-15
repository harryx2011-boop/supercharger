// What the built-in AI may do, per area. Raising or lowering a level asks Windows for permission, so
// the AI cannot raise its own; Expert changes always ask Windows first, whatever the level.
import { useState } from "react"
import { Focusable } from "@/components/focusable"
import { call, useCall } from "@/lib/api/call"
import { sampleLevels, type Levels as LevelsData, type Ok } from "@/features/ai/api"
import { AREAS, LEVEL_LABEL, LEVELS, ordered, type Level } from "@/features/ai/levels"
import { Notice } from "@/ui/Notice"
import { RiskFilter } from "@/ui/RiskFilter"
import { Row } from "@/ui/Row"
import { Section } from "@/ui/Section"
import { Loaded } from "../safety/Loaded"

/** The areas whose tools go past Watch. */
const EDITABLE = ["memory", "storage", "cpu", "tweaks"]
const OPTIONS = LEVELS.map((id) => ({ id, label: LEVEL_LABEL[id] }))

type LevelRowsProps = { data: LevelsData; pending: string | null; onSet: (area: string, level: Level) => void }

export function LevelRows({ data, pending, onSet }: LevelRowsProps) {
  return (
    <>
      {!data.service && <Notice kind="empty" message="The Supercharger service is not answering, so every area stays at Watch." />}
      {ordered(data.levels)
        .filter((r) => EDITABLE.includes(r.area))
        .map((r) => {
          const a = AREAS.find((x) => x.id === r.area)!
          return (
            <Row
              key={r.area}
              title={a.label}
              pending={pending === r.area}
              sentence={
                <>
                  <span className="block">{pending === r.area ? "Confirm in the permission prompt…" : a.detail}</span>
                  <span className="mt-2 block">
                    <RiskFilter label={`${a.label} AI level`} options={OPTIONS} value={r.level} onChange={(id) => pending === null && onSet(r.area, id as Level)} />
                  </span>
                </>
              }
            />
          )
        })}
    </>
  )
}

export function Levels() {
  const lv = useCall<LevelsData>("levels_get", {}, sampleLevels)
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
    <Focusable id="levels" className="rounded-lg">
      <Section title="What the AI May Do">
        <Loaded res={lv.res} what="the AI levels" reload={lv.reload} rows={4}>
          {(l) => <LevelRows data={l} pending={pending} onSet={set} />}
        </Loaded>
        {msg && <Notice kind="error" message={msg} />}
        <p className="mt-3 text-14 text-muted-foreground">
          Watch reads. Clean runs safe cleanups. Tune makes safe tweaks and asks you first. Each change asks Windows for permission, and Expert changes always ask Windows first, at any level.
        </p>
      </Section>
    </Focusable>
  )
}
