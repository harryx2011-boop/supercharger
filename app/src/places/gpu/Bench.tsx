// Quick AI benchmark: the WebGPU matrix multiply in this window, recorded with `bench_record` so the
// history shows how drivers, tweaks and levels moved it.
import { useState } from "react"
import { benchRecord, sampleBenchHistory, type BenchEntry } from "@/lib/api/bench"
import { useCall } from "@/lib/api/call"
import { webgpuMatmul } from "@/lib/webgpu-bench"
import { toDate } from "@/features/dashboard/levels"
import { Button } from "@/ui/Button"
import { Notice } from "@/ui/Notice"
import { Row } from "@/ui/Row"
import { Loaded } from "../safety/Loaded"

export function Bench() {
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
    <>
      <Row
        title={
          last ? (
            <span className="font-mono tabular text-20">
              {Math.round(last.gflops).toLocaleString("en-US")} <span className="text-14 font-normal text-muted-foreground">GFLOPS on {last.adapter}</span>
            </span>
          ) : (
            "Not run yet"
          )
        }
        sentence="A matrix multiply on the GPU, the core sum of every AI model."
        control={
          <Button disabled={running} onClick={() => void run()}>
            {running ? "Running…" : "Run"}
          </Button>
        }
      />
      {note && <Notice kind="empty" message={note} />}
      <Loaded res={hist.res} what="the benchmark history" reload={hist.reload} rows={2}>
        {(rows) => {
          const runs = rows.filter((r) => r.kind === "webgpu").slice(-5).reverse()
          return runs.length === 0 ? (
            <Notice kind="empty" message="No runs saved yet." />
          ) : (
            <>
              {runs.map((r) => (
                <Row
                  key={`${r.t}`}
                  title={<span className="font-mono tabular text-14">{r.score} {r.unit}</span>}
                  sentence={`${toDate(r.t).toLocaleDateString("en-US", { month: "short", day: "numeric" })}, ${r.label}`}
                />
              ))}
            </>
          )
        }}
      </Loaded>
    </>
  )
}
