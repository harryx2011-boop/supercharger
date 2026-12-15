// The 10-minute stress test, streaming live: full GPU load while clocks, temperature and errors are watched.
import { useState } from "react"
import { endGpuJob, stopGpuJob, trackGpuJob, useGpuJob } from "@/features/gpu/gpu-job"
import { startStress, type StressEvent } from "@/features/gpu/tools"
import { cn } from "@/lib/utils"
import { Button } from "@/ui/Button"
import { Notice } from "@/ui/Notice"
import { Row } from "@/ui/Row"

const MINUTES = 10
type Phase = "idle" | "running" | "done" | "unbuilt" | "error"

function Stat({ label, value }: { label: string; value: string }) {
  return (
    <div className="flex flex-col">
      <dt className="text-14 text-muted-foreground">{label}</dt>
      <dd className="font-mono tabular text-20 font-semibold">{value}</dd>
    </div>
  )
}

export function Stress() {
  const [phase, setPhase] = useState<Phase>("idle")
  const [ev, setEv] = useState<StressEvent | null>(null)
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
    if (!finished) trackGpuJob({ id: r.jobId, kind: "stress", unlisten: r.stop })
  }

  async function stop() {
    await stopGpuJob()
    setPhase("idle")
  }

  const running = phase === "running" || left
  const pct = ev ? Math.min(100, (ev.elapsedS / (MINUTES * 60)) * 100) : 0
  return (
    <>
      <Row
        title={`Full load for ${MINUTES} minutes`}
        sentence="Checks that clocks and errors hold. Run it after any clock or power change."
        control={
          running ? (
            <Button onClick={() => void stop()}>Stop</Button>
          ) : (
            <Button disabled={!!gpuJob} onClick={() => void start()}>
              Start
            </Button>
          )
        }
      />
      {phase === "unbuilt" && <Notice kind="empty" message="The stress test arrives with the next Supercharger update." />}
      {phase === "error" && <Notice kind="error" message="The stress test could not start." />}
      {left && <Notice kind="empty" message="Still running from before. Stop it here or let it finish." />}
      {ev && (
        <div className="flex flex-col gap-4 border-b border-border px-3 py-4">
          <div role="progressbar" aria-label="Stress test progress" aria-valuenow={Math.round(pct)} aria-valuemin={0} aria-valuemax={100} className="h-1 bg-line-ctl">
            <div className="h-full bg-foreground" style={{ width: `${pct}%` }} />
          </div>
          <dl className="grid grid-cols-3 gap-4 sm:grid-cols-5">
            <Stat label="Elapsed" value={`${Math.floor(ev.elapsedS / 60)}:${String(ev.elapsedS % 60).padStart(2, "0")}`} />
            <Stat label="Load" value={`${Math.round(ev.util)}%`} />
            <Stat label="Temp" value={`${Math.round(ev.tempC)} °C`} />
            <Stat label="Clock" value={`${Math.round(ev.clockMhz)} MHz`} />
            <Stat label="Errors" value={String(ev.errors)} />
          </dl>
          {phase === "done" && (
            <p className={cn("text-14 font-medium", ev.stable ? "text-status-ok" : "text-destructive")}>
              {ev.stable ? `Stable: ${MINUTES} minutes at full load with no errors.` : `Not stable: ${ev.errors} error${ev.errors === 1 ? "" : "s"}. Lower the clock offset and try again.`}
            </p>
          )}
        </div>
      )}
    </>
  )
}
