// Duplicate files (plan Q90): a hash scan with live progress; in each group the oldest copy
// stays unticked (kept), the others are ticked and go to the Recycle Bin only after a confirm.
import { useState } from "react"
import { Copy } from "@phosphor-icons/react"
import { Button } from "@/components/ui/button"
import { Checkbox } from "@/components/ui/checkbox"
import { JobRow } from "@/components/ui/job-row"
import { Panel } from "@/components/ui/panel"
import { StatusPill } from "@/components/ui/status-pill"
import { Unavailable } from "@/components/res-state"
import { bytes } from "@/lib/format"
import { dupesResult, storageDupes, type Progress } from "./api"
import { RecycleConfirm } from "./SpaceMap"
import { isLastCopy, preselect, type DupeGroup } from "./tree"

const MIN_BYTES = 1024 ** 2

export function DupesPanel({ root }: { root: string }) {
  const [groups, setGroups] = useState<DupeGroup[] | null>(null)
  const [picked, setPicked] = useState<Set<string>>(new Set())
  const [prog, setProg] = useState<Progress | null>(null)
  const [state, setState] = useState<"idle" | "running" | "unbuilt" | "error">("idle")
  const [sample, setSample] = useState(false)
  const [confirm, setConfirm] = useState<string[]>([])
  const [note, setNote] = useState<string | null>(null)

  async function find() {
    setState("running")
    setGroups(null)
    const job = await storageDupes(`${root}\\`, MIN_BYTES, async (p) => {
      setProg(p)
      if (!p.done) return
      const r = await dupesResult(p.jobId)
      if (r.kind === "live" || r.kind === "sample") {
        setGroups(r.data.groups)
        setPicked(preselect(r.data.groups))
        setSample(r.kind === "sample")
        setState("idle")
      } else setState(r.kind === "unbuilt" ? "unbuilt" : "error")
    })
    if (!job.ok) setState(job.res.kind === "unbuilt" ? "unbuilt" : "error")
  }

  const flip = (path: string, on: boolean) => setPicked((s) => {
    const n = new Set(s)
    if (on) n.add(path)
    else n.delete(path)
    return n
  })
  const freed = groups?.reduce((a, g) => a + g.files.filter((f) => picked.has(f.path)).length * g.bytes, 0) ?? 0

  return (
    <Panel
      title="Duplicate files"
      description={`Copies of the same file on ${root}, 1 MB and up. The oldest copy is kept.`}
      action={sample && <StatusPill tone="idle" live={false}>Sample data</StatusPill>}
      footer={
        groups?.length ? (
          <div className="flex w-full items-center gap-3">
            <span className="tabular text-sm text-muted-foreground">{picked.size} ticked · frees {bytes(freed)}</span>
            <Button className="ml-auto rounded-full" disabled={!picked.size} onClick={() => setConfirm([...picked])}>
              Recycle ticked copies
            </Button>
          </div>
        ) : undefined
      }
    >
      <div className="flex flex-col gap-3">
        {!groups && state !== "running" && (
          <Button variant="outline" className="self-start rounded-full" onClick={find}>
            <Copy /> Find duplicates on {root}
          </Button>
        )}
        {state === "unbuilt" && <Unavailable what="the duplicate finder" compact />}
        {state === "error" && <p className="text-sm text-destructive">The duplicate scan could not run.</p>}
        {state === "running" && <JobRow state="running" title={prog ? `${prog.files.toLocaleString()} files hashed` : "Starting"} detail="Comparing" />}
        {groups?.length === 0 && <p className="text-sm text-muted-foreground">No duplicates found.</p>}
        {groups?.map((g) => (
          <div key={g.hash} className="rounded-xl border p-3">
            <p className="tabular mb-2 text-xs text-muted-foreground">{g.files.length} copies · {bytes(g.bytes)} each</p>
            {g.files.map((f) => (
              <label key={f.path} className="flex items-center gap-2 py-0.5 text-sm">
                <Checkbox checked={picked.has(f.path)} disabled={isLastCopy(g, picked, f.path)} onCheckedChange={(v) => flip(f.path, v === true)} />
                <span className="min-w-0 flex-1 truncate" title={f.path}>{f.path}</span>
                {!picked.has(f.path) && <span className="text-xs text-muted-foreground">Kept</span>}
              </label>
            ))}
          </div>
        ))}
        {note && <p className="text-sm text-muted-foreground" role="status">{note}</p>}
      </div>
      <RecycleConfirm
        paths={confirm}
        onClose={() => setConfirm([])}
        onDone={(t) => {
          setConfirm([])
          setNote(t)
          setGroups(null)
        }}
      />
    </Panel>
  )
}
