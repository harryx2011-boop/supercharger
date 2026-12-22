// Quick AI benchmark (plan Q91): the WebGPU matmul in this window, recorded with `bench_record`
// so the history shows how drivers, tweaks and levels moved it.
import { useState } from "react"
import { Play } from "@phosphor-icons/react"
import CountUp from "@/components/bits/CountUp"
import { Resolved, SampleMark } from "@/components/res-state"
import { Button } from "@/components/ui/button"
import { Panel } from "@/components/ui/panel"
import { benchRecord, sampleBenchHistory, type BenchEntry } from "@/lib/api/bench"
import { useCall } from "@/lib/api/call"
import { toDate } from "@/features/dashboard/levels"
import { webgpuMatmul } from "@/lib/webgpu-bench"

export function AiBench() {
  const hist = useCall<BenchEntry[]>("bench_history", {}, sampleBenchHistory)
  const [running, setRunning] = useState(false)
  const [last, setLast] = useState<{ gflops: number; adapter: string } | null>(null)
  const [note, setNote] = useState<string | null>(null)

  async function run() {
    setRunning(true)
    setNote(null)
    const r = await webgpuMatmul()
    setRunning(false)
    if (!r.ok) return setNote(r.message)
    setLast(r)
    const rec = await benchRecord({ kind: "webgpu", score: Math.round(r.gflops), unit: "GFLOPS", label: "Quick AI benchmark" })
    if (rec.kind === "unbuilt") setNote("Saving results arrives with the next update; this run is shown but not kept.")
    hist.reload()
  }

  return (
    <Panel
      title="Quick AI benchmark"
      description="A matrix multiply on the GPU, the core sum of every AI model."
      action={
        <Button size="sm" className="rounded-full" disabled={running} onClick={run}>
          <Play /> {running ? "Running…" : "Run"}
        </Button>
      }
    >
      <div className="flex flex-col gap-4">
        <p className="tabular text-4xl font-semibold tracking-tight">
          {last ? <CountUp to={Math.round(last.gflops)} duration={1} trigger="load" separator="," /> : "—"}
          <span className="ml-2 text-base font-normal text-muted-foreground">GFLOPS{last ? ` on ${last.adapter}` : ""}</span>
        </p>
        {note && <p className="text-sm text-muted-foreground" role="status">{note}</p>}
        <div className="flex items-center justify-between border-t pt-3">
          <p className="text-sm font-medium">Earlier runs</p>
          <SampleMark res={hist.res} />
        </div>
        <Resolved res={hist.res} what="benchmark history" compact>
          {(rows) =>
            rows.length === 0 ? (
              <p className="text-sm text-muted-foreground">No runs saved yet.</p>
            ) : (
              <ul className="flex flex-col gap-1 text-sm">
                {rows.filter((r) => r.kind === "webgpu").slice(-5).reverse().map((r) => (
                  <li key={`${r.t}`} className="flex justify-between gap-3">
                    <span className="text-muted-foreground">{toDate(r.t).toLocaleDateString("en-US", { month: "short", day: "numeric" })} · {r.label}</span>
                    <span className="tabular">{r.score} {r.unit}</span>
                  </li>
                ))}
              </ul>
            )
          }
        </Resolved>
      </div>
    </Panel>
  )
}
