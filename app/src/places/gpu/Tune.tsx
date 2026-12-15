// Auto-tune, streaming live: raises the core clock step by step, tests each, and keeps the last stable
// one. Keep puts that offset in the Apply bar; it never writes by itself.
import { useState } from "react"
import { endGpuJob, stopGpuJob, trackGpuJob, useGpuJob } from "@/features/gpu/gpu-job"
import { startTune, type TuneEvent } from "@/features/gpu/tools"
import { cn } from "@/lib/utils"
import { Button } from "@/ui/Button"
import { Notice } from "@/ui/Notice"
import { Row } from "@/ui/Row"
import { Range } from "./Range"

const STEP = 15
type Phase = "idle" | "running" | "done" | "unbuilt" | "error"

export function Tune({ onKeep }: { onKeep: (offsetMhz: number) => void }) {
  const [max, setMax] = useState(150)
  const [phase, setPhase] = useState<Phase>("idle")
  const [steps, setSteps] = useState<TuneEvent[]>([])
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
    if (!finished) trackGpuJob({ id: r.jobId, kind: "tune", unlisten: r.stop })
  }

  async function stop() {
    await stopGpuJob()
    setPhase("idle")
  }

  const best = last?.bestOffsetMhz ?? 0
  return (
    <>
      <Row
        title="Find a stable core clock"
        sentence="Raises the core clock step by step, testing each, and keeps the last stable one."
        control={
          busy ? (
            <Button onClick={() => void stop()}>Stop</Button>
          ) : (
            <Button disabled={!!gpuJob} onClick={() => void start()}>
              {phase === "done" ? "Run again" : "Start"}
            </Button>
          )
        }
      />
      <div className="flex flex-col gap-3 border-b border-border px-3 py-4">
        <div className="flex flex-wrap items-center gap-4 text-14">
          <span className="text-muted-foreground">Try up to</span>
          <Range className="w-56" label="Highest offset to try" value={max} min={30} max={300} step={STEP} onChange={setMax} />
          <span className="font-mono tabular">
            +{max} MHz, {total} steps of {STEP} MHz, 1 min each
          </span>
        </div>
        <div className="flex flex-wrap gap-1.5" aria-label="Steps">
          {Array.from({ length: total }, (_, i) => {
            const s = steps.find((x) => x.step === i + 1)
            return <span key={i} title={`+${(i + 1) * STEP} MHz${s ? (s.stable ? ", held" : ", failed") : ""}`} className={cn("size-2.5 rounded-full", !s ? "bg-led-off" : s.stable ? "bg-status-ok" : "bg-destructive")} />
          })}
        </div>
        {phase === "running" && last && (
          <p className="font-mono tabular text-14 text-muted-foreground">
            Step {last.step}: +{last.offsetMhz} MHz {last.stable ? "held" : "failed"}
          </p>
        )}
      </div>
      {phase === "unbuilt" && <Notice kind="empty" message="Auto-tune arrives with the next Supercharger update." />}
      {phase === "error" && <Notice kind="error" message="Auto-tune could not start." />}
      {left && <Notice kind="empty" message="Still running from before. Stop it here or let it finish." />}
      {phase === "done" && last && (
        <Row title={`Best stable: +${best} MHz`} sentence={last.message ?? "The last step that held."} control={best ? <Button onClick={() => onKeep(best)}>Keep +{best} MHz</Button> : undefined} />
      )}
    </>
  )
}
