// The performance dial that really applies (plan Q75, Q82, Q83): it starts on the applied
// level, the pill says what is applied and when, Apply runs one UAC prompt, and the bolt
// charges while it works. Surge is the only purple level.
import { useEffect, useState } from "react"
import { Lightning } from "@phosphor-icons/react"
import { DotBolt } from "@/components/brand/dot-bolt"
import { Dial } from "@/components/dial/dial"
import { Button } from "@/components/ui/button"
import { Checkbox } from "@/components/ui/checkbox"
import { StatusPill } from "@/components/ui/status-pill"
import type { useBeforeAfter } from "@/lib/use-before-after"
import { exclusive } from "@/features/gpu/apply"
import { levelApply, levelCurrent, type LevelNow } from "@/features/gpu/tools"
import { failText } from "@/lib/api/reply"
import { dialFor, levelFor, levelLabel } from "./levels"

const PLAN = { quiet: "Balanced plan · GPU at 80 %", balanced: "Balanced plan · stock GPU", max: "Ultimate plan · stock GPU", surge: "Ultimate plan · max GPU limit · Optimize" }

export function LevelDial({ ba }: { ba: ReturnType<typeof useBeforeAfter> }) {
  const [value, setValue] = useState(50)
  const [now, setNow] = useState<LevelNow | null>(null)
  const [state, setState] = useState<"reading" | "ready" | "unbuilt" | "sample">("reading")
  const [busy, setBusy] = useState(false)
  const [measure, setMeasure] = useState(true)
  const [note, setNote] = useState<string | null>(null)
  const lv = levelFor(value)

  useEffect(() => {
    levelCurrent().then((r) => {
      if (r.kind === "unbuilt") return setState("unbuilt")
      if (r.kind === "error") return setState("ready")
      setNow(r.data)
      setValue(dialFor(r.data.level))
      setState(r.kind === "sample" ? "sample" : "ready")
    })
  }, [])

  async function apply() {
    setBusy(true)
    setNote(null)
    const change = () =>
      exclusive(async () => {
        const r = await levelApply(lv.id)
        if (r.kind === "unbuilt") return { ok: false, text: "Applying levels is not available yet." }
        if (r.kind === "error") return { ok: false, text: failText(r.message, "Windows refused the change.") }
        if (!r.data.ok) return { ok: false, text: failText(r.data.message, "Windows refused the change.") }
        setNow({ level: r.data.level, appliedAt: r.data.appliedAt, powerPlan: r.data.powerPlan })
        return { ok: true, text: r.data.message ?? `${lv.name} is on: ${r.data.powerPlan}${r.data.gpuLimitW ? `, GPU ${r.data.gpuLimitW} W` : ""}.` }
      })
    if (measure) await ba.run(change)
    else setNote((await change()).text)
    setBusy(false)
  }

  const appliedHere = now?.level === lv.id
  return (
    <section className="flex flex-col items-center gap-3 rounded-3xl border bg-card px-8 py-6">
      <Dial value={value} onValueChange={setValue} step={1} size={280} label="Performance level" valueText={lv.name} surge={lv.surge} disabled={busy}>
        <div className="flex flex-col items-center">
          <span className={lv.surge ? "text-4xl font-semibold tracking-tight text-surge" : "text-4xl font-semibold tracking-tight"}>{lv.name}</span>
          <span className="max-w-40 text-center text-xs text-muted-foreground">{PLAN[lv.id]}</span>
        </div>
      </Dial>
      {state === "unbuilt" ? (
        <StatusPill tone="idle" live={false}>Levels arrive with the next update</StatusPill>
      ) : (
        <span className="flex items-center gap-2">
          <StatusPill tone={now?.level ? "ok" : "idle"} live={false}>{levelLabel(now?.level ?? null, now?.appliedAt ?? null)}</StatusPill>
          {state === "sample" && <StatusPill tone="idle" live={false}>Sample</StatusPill>}
        </span>
      )}
      {state !== "unbuilt" && (
        <div className="flex flex-col items-center gap-2">
          <span className="flex items-center gap-3">
            {busy && <DotBolt size={28} charging title="Applying" />}
            <Button className={lv.surge ? "rounded-full bg-surge text-white hover:bg-surge/90" : "rounded-full"} disabled={busy || appliedHere || state === "reading"} onClick={apply}>
              <Lightning /> {appliedHere ? `${lv.name} is applied` : busy ? "Applying…" : `Apply ${lv.name}`}
            </Button>
          </span>
          <label className="flex items-center gap-2 text-xs text-muted-foreground">
            <Checkbox checked={measure} onCheckedChange={(v) => setMeasure(v === true)} /> Measure before and after
          </label>
          {note && <p className="max-w-64 text-center text-xs text-muted-foreground" role="status">{note}</p>}
        </div>
      )}
    </section>
  )
}
