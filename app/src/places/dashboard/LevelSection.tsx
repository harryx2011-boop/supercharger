import { useEffect, useState } from "react"
import { DotBolt } from "@/components/brand/dot-bolt"
import { exclusive } from "@/features/gpu/apply"
import { levelApply, levelCurrent, type LevelNow } from "@/features/gpu/tools"
import { levelLabel, type LevelId } from "@/features/dashboard/levels"
import { LEVEL_NAME } from "@/features/dashboard/profiles"
import { failText } from "@/lib/api/reply"
import { useBeforeAfter } from "@/lib/use-before-after"
import { latestSnap } from "@/lib/use-live"
import { Button } from "@/ui/Button"
import { RiskFilter } from "@/ui/RiskFilter"
import { Row } from "@/ui/Row"
import { RowSkeleton } from "@/ui/RowSkeleton"
import { Section } from "@/ui/Section"
import { Switch } from "@/ui/Switch"
import { StatusLine } from "../apps/StatusLine"
import { BeforeAfterRows } from "./BeforeAfterRows"
import { LEVEL_OPTIONS, PLAN } from "./dashboard-rules"

type Phase = "reading" | "ready" | "unbuilt"

/** The performance level on one row: pick one of four, see what it sets, apply it with one Windows prompt. Measuring around the change is its own row. */
export function LevelSection() {
  const ba = useBeforeAfter(latestSnap)
  const [picked, setPicked] = useState<LevelId>("balanced")
  const [now, setNow] = useState<LevelNow | null>(null)
  const [phase, setPhase] = useState<Phase>("reading")
  const [busy, setBusy] = useState(false)
  const [measure, setMeasure] = useState(true)
  const [note, setNote] = useState<string | null>(null)

  useEffect(() => {
    levelCurrent().then((r) => {
      if (r.kind === "unbuilt") return setPhase("unbuilt")
      if (r.kind === "error") return setPhase("ready")
      setNow(r.data)
      if (r.data.level) setPicked(r.data.level)
      setPhase("ready")
    })
  }, [])

  async function apply() {
    setBusy(true)
    setNote(null)
    const change = () =>
      exclusive(async () => {
        const r = await levelApply(picked)
        if (r.kind === "unbuilt") return { ok: false, text: "Applying levels is not available yet." }
        if (r.kind === "error") return { ok: false, text: failText(r.message, "Windows refused the change.") }
        if (!r.data.ok) return { ok: false, text: failText(r.data.message, "Windows refused the change.") }
        setNow({ level: r.data.level, appliedAt: r.data.appliedAt, powerPlan: r.data.powerPlan })
        return { ok: true, text: r.data.message ?? `${LEVEL_NAME[picked]} is on: ${r.data.powerPlan}${r.data.gpuLimitW ? `, GPU ${r.data.gpuLimitW} W` : ""}.` }
      })
    if (measure) await ba.run(change)
    else setNote((await change()).text)
    setBusy(false)
  }

  const appliedHere = now?.level === picked
  return (
    <Section title="Level">
      {phase === "reading" ? (
        <RowSkeleton count={2} />
      ) : phase === "unbuilt" ? (
        <Row title="Levels arrive with the next update" sentence="Quiet, Balanced, Max and Surge set the power plan and the GPU limit in one step." />
      ) : (
        <>
          <Row
            title={levelLabel(now?.level ?? null, now?.appliedAt ?? null)}
            sentence={PLAN[picked]}
            columns={[{ width: 320, children: <RiskFilter label="Performance level" options={LEVEL_OPTIONS} value={picked} onChange={(id) => setPicked(id as LevelId)} /> }]}
            control={
              <>
                {busy && <DotBolt size={28} charging title="Applying" />}
                <Button disabled={busy || appliedHere} onClick={apply}>
                  {appliedHere ? `${LEVEL_NAME[picked]} is applied` : busy ? "Applying…" : `Apply ${LEVEL_NAME[picked]}`}
                </Button>
              </>
            }
          />
          <Row
            title="Measure before and after"
            sentence="Runs the latency, CPU and GPU tests around the change. It takes about half a minute."
            control={
              <>
                <span className="w-8 text-right text-14 text-muted-foreground">{measure ? "On" : "Off"}</span>
                <Switch checked={measure} onCheckedChange={setMeasure} disabled={busy} label="Measure before and after" />
              </>
            }
          />
        </>
      )}
      {note && <StatusLine text={note} />}
      <BeforeAfterRows state={ba.state} />
    </Section>
  )
}
