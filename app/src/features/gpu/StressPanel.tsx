// The 10-minute stress test and auto-tune (plan Q92), both streaming live. Auto-tune's steps
// are LED dots: lit green when the step held, red where it failed (concept: LED panel).
import { useState } from "react"
import { Fire, Play, Stop, Wrench } from "@phosphor-icons/react"
import { Unavailable } from "@/components/res-state"
import { Button } from "@/components/ui/button"
import { Panel } from "@/components/ui/panel"
import { Progress } from "@/components/ui/progress"
import { Slider } from "@/components/ui/slider"
import { StatusPill } from "@/components/ui/status-pill"
import { cn } from "@/lib/utils"
import { ApplyBar } from "./ApplyBar"
import { endGpuJob, stopGpuJob, trackGpuJob, useGpuJob } from "./gpu-job"
import { startStress, startTune, type StressEvent, type TuneEvent } from "./tools"

const MINUTES = 10
type Phase = "idle" | "running" | "done" | "unbuilt" | "error"

export function StressPanel() {
  const [phase, setPhase] = useState<Phase>("idle")
  const [ev, setEv] = useState<StressEvent | null>(null)
  const [sample, setSample] = useState(false)
  const gpuJob = useGpuJob()
  const left = gpuJob?.kind === "stress" && phase !== "running"

  async function start() {
    setPhase("running")
    setEv(null)
    let finished = false
    const r = await startStress(MINUTES, (e) => {
      setEv(e)
      if (!e.done) return
      finished = true
      setPhase("done")
      endGpuJob(e.jobId)
    })
    if (!r.ok) return setPhase(r.res.kind === "unbuilt" ? "unbuilt" : "error")
    setSample(r.sample)
    if (!finished) trackGpuJob({ id: r.jobId, kind: "stress", unlisten: r.stop })
  }
  async function stop() {
    await stopGpuJob()
    setPhase("idle")
  }

  const stat = (label: string, v: string) => (
    <div className="flex flex-col">
      <span className="text-xs text-muted-foreground">{label}</span>
      <span className="tabular text-lg font-semibold">{v}</span>
    </div>
  )
  return (
    <Panel
      title="Stress test"
      description={`Full GPU load for ${MINUTES} minutes; checks clocks and errors hold.`}
      action={
        <span className="flex items-center gap-2">
          {sample && <StatusPill tone="idle" live={false}>Sample data</StatusPill>}
          {phase === "running" || left ? (
            <Button size="sm" variant="outline" className="rounded-full" onClick={stop}><Stop /> Stop</Button>
          ) : (
            <Button size="sm" className="rounded-full" disabled={!!gpuJob} onClick={start}><Play /> Start</Button>
          )}
        </span>
      }
    >
      {phase === "unbuilt" ? (
        <Unavailable what="the stress test" compact />
      ) : phase === "error" ? (
        <p className="text-sm text-destructive">The stress test could not start.</p>
      ) : ev ? (
        <div className="flex flex-col gap-4">
          <Progress value={(ev.elapsedS / (MINUTES * 60)) * 100} className="h-2" />
          <div className="grid grid-cols-3 gap-4 sm:grid-cols-5">
            {stat("Elapsed", `${Math.floor(ev.elapsedS / 60)}:${String(ev.elapsedS % 60).padStart(2, "0")}`)}
            {stat("Load", `${Math.round(ev.util)}%`)}
            {stat("Temp", `${Math.round(ev.tempC)} °C`)}
            {stat("Clock", `${Math.round(ev.clockMhz)} MHz`)}
            {stat("Errors", String(ev.errors))}
          </div>
          {phase === "done" && (
            <p className={cn("text-sm font-medium", ev.stable ? "text-[var(--status-ok)]" : "text-destructive")}>
              {ev.stable ? `Stable: ${MINUTES} minutes at full load with no errors.` : `Not stable: ${ev.errors} error${ev.errors === 1 ? "" : "s"}. Lower the clock offset and try again.`}
            </p>
          )}
        </div>
      ) : (
        <p className="flex items-center gap-2 text-sm text-muted-foreground">
          <Fire className="size-4" /> {phase === "running" ? "Starting the load…" : left ? "Still running from before. Stop it here or let it finish." : "Run it after any clock or power change."}
        </p>
      )}
    </Panel>
  )
}

export function AutotunePanel({ onApplied }: { onApplied: () => void }) {
  const [max, setMax] = useState(150)
  const [phase, setPhase] = useState<Phase>("idle")
  const [steps, setSteps] = useState<TuneEvent[]>([])
  const [sample, setSample] = useState(false)
  const STEP = 15
  const last = steps[steps.length - 1]
  const total = Math.floor(max / STEP)
  const gpuJob = useGpuJob()
  const left = gpuJob?.kind === "tune" && phase !== "running"
  const busy = phase === "running" || left

  async function start() {
    setPhase("running")
    setSteps([])
    let finished = false
    const r = await startTune({ stepMhz: STEP, maxMhz: max, secondsPerStep: 60 }, (e) => {
      setSteps((s) => [...s.filter((x) => x.step !== e.step), e])
      if (!e.done) return
      finished = true
      setPhase("done")
      endGpuJob(e.jobId)
    })
    if (!r.ok) return setPhase(r.res.kind === "unbuilt" ? "unbuilt" : "error")
    setSample(r.sample)
    if (!finished) trackGpuJob({ id: r.jobId, kind: "tune", unlisten: r.stop })
  }
  async function stop() {
    await stopGpuJob()
    setPhase("idle")
  }

  return (
    <Panel
      title="Auto-tune"
      description="Raises the core clock step by step, testing each, and keeps the last stable one."
      action={sample && <StatusPill tone="idle" live={false}>Sample data</StatusPill>}
    >
      <div className="flex flex-col gap-4">
        <div className="flex flex-col gap-2">
          <div className="flex justify-between text-sm">
            <span className="text-muted-foreground">Try up to</span>
            <span className="tabular font-medium">+{max} MHz · {total} steps of {STEP} MHz, 1 min each</span>
          </div>
          <Slider value={[max]} min={30} max={300} step={STEP} disabled={busy} onValueChange={([v]) => setMax(v)} aria-label="Highest offset to try" />
        </div>
        <div className="flex flex-wrap gap-1.5" aria-label="Steps">
          {Array.from({ length: total }, (_, i) => {
            const s = steps.find((x) => x.step === i + 1)
            return <span key={i} title={`+${(i + 1) * STEP} MHz`} className={cn("size-2.5 rounded-full transition-colors duration-500", !s ? "bg-foreground/12" : s.stable ? "bg-[var(--status-ok)]" : "bg-destructive")} />
          })}
        </div>
        {phase === "unbuilt" && <Unavailable what="auto-tune" compact />}
        {phase === "error" && <p className="text-sm text-destructive">Auto-tune could not start.</p>}
        {phase === "running" && last && <p className="tabular text-sm text-muted-foreground">Step {last.step}: +{last.offsetMhz} MHz {last.stable ? "held" : "failed"}</p>}
        {left && <p className="text-sm text-muted-foreground">Still running from before. Stop it here or let it finish.</p>}
        {phase === "done" && last && (
          <div className="flex flex-col gap-2">
            <p className="text-sm font-medium">Best stable: +{last.bestOffsetMhz ?? 0} MHz{last.message ? ` · ${last.message}` : ""}</p>
            {!!last.bestOffsetMhz && <ApplyBar label={`Keep +${last.bestOffsetMhz} MHz`} onApplied={onApplied} action={() => ({ kind: "set_gpu", coreOffsetMhz: last.bestOffsetMhz })} />}
          </div>
        )}
        {busy ? (
          <Button variant="outline" className="self-start rounded-full" onClick={stop}>
            <Stop /> Stop auto-tune
          </Button>
        ) : phase !== "done" && (
          <Button variant="outline" className="self-start rounded-full" disabled={!!gpuJob} onClick={start}>
            <Wrench /> Start auto-tune
          </Button>
        )}
      </div>
    </Panel>
  )
}
