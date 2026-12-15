// Duplicate files: a hash scan with live progress. In each group the oldest copy stays unticked
// (kept) and the others are ticked; they go to the Recycle Bin only after a confirm.
import { useState } from "react"
import { dupesResult, recycle, storageDupes, type Progress } from "@/features/storage/api"
import { isLastCopy, preselect, type DupeGroup } from "@/features/storage/tree"
import { bytes } from "@/lib/format"
import { Button } from "@/ui/Button"
import { Notice } from "@/ui/Notice"
import { RowSkeleton } from "@/ui/RowSkeleton"
import { InlineConfirm } from "./InlineConfirm"

const MIN_BYTES = 1024 ** 2

export function DupesTab({ root }: { root: string }) {
  const [groups, setGroups] = useState<DupeGroup[] | null>(null)
  const [picked, setPicked] = useState<Set<string>>(new Set())
  const [prog, setProg] = useState<Progress | null>(null)
  const [state, setState] = useState<"idle" | "running" | "error">("idle")
  const [error, setError] = useState("The duplicate scan could not run.")
  const [asking, setAsking] = useState(false)
  const [note, setNote] = useState<string | null>(null)

  const fail = (message: string) => (setState("error"), setError(message))

  async function find() {
    setState("running")
    setGroups(null)
    setNote(null)
    const job = await storageDupes(`${root}\\`, MIN_BYTES, async (p) => {
      setProg(p)
      if (!p.done) return
      const r = await dupesResult(p.jobId)
      if (r.kind === "live" || r.kind === "sample") {
        setGroups(r.data.groups)
        setPicked(preselect(r.data.groups))
        setState("idle")
      } else fail(r.kind === "unbuilt" ? "The duplicate finder is not available yet." : r.message)
    })
    if (!job.ok) fail(job.res.kind === "unbuilt" ? "The duplicate finder is not available yet." : job.res.kind === "error" ? job.res.message : "The duplicate scan could not start.")
  }

  async function recycleTicked() {
    setAsking(false)
    const r = await recycle([...picked])
    setNote(r.kind === "live" || r.kind === "sample" ? `${r.data.recycled} moved to the Recycle Bin${r.data.failed.length ? `, ${r.data.failed.length} could not be moved` : ""}.` : r.kind === "unbuilt" ? "Removing files is not available yet." : r.message)
    setGroups(null)
  }

  const flip = (path: string, on: boolean) =>
    setPicked((s) => {
      const next = new Set(s)
      if (on) next.add(path)
      else next.delete(path)
      return next
    })
  const freed = groups?.reduce((a, g) => a + g.files.filter((f) => picked.has(f.path)).length * g.bytes, 0) ?? 0

  if (state === "running") return <RowSkeleton count={prog ? 2 : 3} />
  if (state === "error") return <Notice kind="error" message={error} action={{ label: "Retry", onClick: () => void find() }} />
  if (!groups)
    return (
      <>
        {note && <Notice kind="empty" message={note} />}
        <div className="flex min-h-18 items-center justify-between gap-6 border-b border-border px-3 py-2.5">
          <p className="text-14 text-muted-foreground">Copies of the same file on {root}, 1 MB and up. The oldest copy is kept.</p>
          <Button onClick={() => void find()}>Find duplicates</Button>
        </div>
      </>
    )
  if (!groups.length) return <Notice kind="empty" message="No duplicates found." action={{ label: "Search again", onClick: () => void find() }} />
  return (
    <div>
      {asking && (
        <InlineConfirm
          title={`Move ${picked.size} file${picked.size === 1 ? "" : "s"} to the Recycle Bin?`}
          body={`Frees ${bytes(freed)}. You can restore them from the Recycle Bin until you empty it.`}
          confirm="Recycle"
          cancel="Keep them"
          onConfirm={() => void recycleTicked()}
          onCancel={() => setAsking(false)}
        />
      )}
      {groups.map((g) => (
        <div key={g.hash} className="border-b border-border px-3 py-3">
          <p className="mb-1 font-mono text-12 tabular-nums text-muted-foreground">
            {g.files.length} copies, {bytes(g.bytes)} each
          </p>
          {g.files.map((f) => (
            <label key={f.path} className="flex min-h-9 items-center gap-3 text-14">
              <input type="checkbox" checked={picked.has(f.path)} disabled={isLastCopy(g, picked, f.path)} onChange={(e) => flip(f.path, e.target.checked)} className="focus-ring size-4 shrink-0 accent-foreground" />
              <span className="min-w-0 flex-1 truncate font-mono text-12" title={f.path}>
                {f.path}
              </span>
              {!picked.has(f.path) && <span className="text-muted-foreground">Kept</span>}
            </label>
          ))}
        </div>
      ))}
      <div className="flex min-h-18 items-center justify-between gap-6 border-b border-border px-3">
        <p className="font-mono text-12 tabular-nums text-muted-foreground">
          {picked.size} ticked, frees {bytes(freed)}
        </p>
        <Button disabled={!picked.size} onClick={() => setAsking(true)}>
          Recycle ticked copies
        </Button>
      </div>
    </div>
  )
}
