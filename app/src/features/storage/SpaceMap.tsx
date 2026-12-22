// Space map + big files (plan Q71, Q89): a deep scan on demand with live progress, then the
// biggest folders as shares of their parent (click to go deeper), compression per folder, and
// the biggest files with a Recycle Bin removal after a confirm.
import { useRef, useState } from "react"
import { ArrowLeft, FileZip, MagnifyingGlass, Trash, X } from "@phosphor-icons/react"
import { call } from "@/lib/api/call"
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@/components/ui/alert-dialog"
import { Button } from "@/components/ui/button"
import { JobRow } from "@/components/ui/job-row"
import { Panel } from "@/components/ui/panel"
import { Segmented } from "@/components/ui/segmented"
import { StatusPill } from "@/components/ui/status-pill"
import { Unavailable } from "@/components/res-state"
import { bytes } from "@/lib/format"
import { recycle, scanResult, storageCompress, storageScan, type Drive, type Progress, type ScanResult } from "./api"
import { compressNote, slices, type TreeNode } from "./tree"

export function RecycleConfirm({ paths, onClose, onDone }: { paths: string[]; onClose: () => void; onDone: (text: string) => void }) {
  return (
    <AlertDialog open={paths.length > 0} onOpenChange={(v) => !v && onClose()}>
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>Move {paths.length} file{paths.length === 1 ? "" : "s"} to the Recycle Bin?</AlertDialogTitle>
          <AlertDialogDescription>You can restore them from the Recycle Bin until you empty it.</AlertDialogDescription>
        </AlertDialogHeader>
        <ul className="max-h-40 overflow-auto text-xs break-all text-muted-foreground">{paths.map((p) => <li key={p}>{p}</li>)}</ul>
        <AlertDialogFooter>
          <AlertDialogCancel className="rounded-full">Keep them</AlertDialogCancel>
          <AlertDialogAction
            className="rounded-full"
            onClick={async () => {
              const r = await recycle(paths)
              onDone(r.kind === "live" || r.kind === "sample" ? `${r.data.recycled} moved to the Recycle Bin${r.data.failed.length ? `, ${r.data.failed.length} could not be moved` : ""}${r.kind === "sample" ? " (sample: nothing moved)" : ""}.` : r.kind === "unbuilt" ? "Removing files is not available yet." : r.message)
            }}
          >
            Recycle
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  )
}

export function SpaceMap({ drives }: { drives: Drive[] }) {
  const [root, setRoot] = useState(drives[0]?.mount ?? "C:")
  const [prog, setProg] = useState<Progress | null>(null)
  const [result, setResult] = useState<{ data: ScanResult; sample: boolean } | null>(null)
  const [trail, setTrail] = useState<TreeNode[]>([])
  const [state, setState] = useState<"idle" | "running" | "unbuilt" | "error">("idle")
  const [note, setNote] = useState<string | null>(null)
  const [toRecycle, setToRecycle] = useState<string[]>([])
  const [packing, setPacking] = useState<{ path: string; p: Progress | null } | null>(null)
  const [toPack, setToPack] = useState<TreeNode | null>(null)
  const packJob = useRef<{ jobId: string; stop: () => void } | null>(null)

  // The running scan, so Cancel can stop the backend job (storage_scan_result with cancel) and the event stream.
  const running = useRef<{ jobId: string; stop: () => void } | null>(null)

  async function cancelScan() {
    const job = running.current
    if (!job) return
    await call("storage_scan_result", { jobId: job.jobId, cancel: true })
    job.stop()
    running.current = null
    setState("idle")
    setNote("Scan cancelled.")
  }

  async function scan() {
    setState("running")
    setResult(null)
    setProg(null)
    setNote(null)
    const job = await storageScan(`${root}\\`, async (p) => {
      setProg(p)
      if (!p.done) return
      const r = await scanResult(p.jobId, root)
      if (r.kind === "live" || r.kind === "sample") {
        setResult({ data: r.data, sample: r.kind === "sample" })
        setTrail([r.data.tree])
        setState("idle")
      } else setState(r.kind === "unbuilt" ? "unbuilt" : "error")
    })
    if (!job.ok) setState(job.res.kind === "unbuilt" ? "unbuilt" : "error")
    else running.current = { jobId: job.jobId, stop: job.stop }
  }

  async function compress(path: string) {
    setPacking({ path, p: null })
    setNote(null)
    const job = await storageCompress(path, true, (p) => {
      setPacking({ path, p })
      if (p.done) {
        packJob.current = null
        setNote(compressNote(path, p))
      }
    })
    if (!job.ok) {
      setPacking(null)
      return setNote(job.res.kind === "unbuilt" ? "Compression is not available yet." : "Compression could not start.")
    }
    packJob.current = { jobId: job.jobId, stop: job.stop }
  }

  async function cancelCompress() {
    const job = packJob.current
    if (!job) return
    await call("storage_scan_result", { jobId: job.jobId, cancel: true })
    job.stop()
    packJob.current = null
    setPacking(null)
    setNote("Compression stopped. Folders it already finished stay compressed.")
  }

  const here = trail[trail.length - 1]
  return (
    <Panel
      title="Space map"
      description="Which folders take the most room."
      action={<span className="flex items-center gap-2">{result?.sample && <StatusPill tone="idle" live={false}>Sample data</StatusPill>}</span>}
    >
      <div className="flex flex-col gap-4">
        <div className="flex flex-wrap items-center gap-3">
          <Segmented aria-label="Drive" value={root} onValueChange={setRoot} options={drives.map((d) => ({ value: d.mount, label: d.mount }))} />
          <Button className="rounded-full" onClick={scan} disabled={state === "running"}>
            <MagnifyingGlass /> {result ? "Scan again" : `Scan ${root}`}
          </Button>
          {state === "running" && (
            <Button variant="outline" className="rounded-full" onClick={cancelScan}>
              <X /> Cancel
            </Button>
          )}
        </div>
        {state === "idle" && !result && (
          <p className="text-sm text-muted-foreground">
            The scan reads every folder on {root} and ranks them by size, biggest files too. A full drive takes a minute or two. Nothing is changed until you pick something.
          </p>
        )}
        {state === "unbuilt" && <Unavailable what="the deep scan" compact />}
        {state === "error" && <p className="text-sm text-destructive">The scan could not run.</p>}
        {state === "running" && (
          <JobRow state="running" title={prog ? `${prog.files.toLocaleString()} files · ${bytes(prog.bytes)}` : "Starting the scan"} detail="Scanning" />
        )}
        {state === "running" && prog && (
          <p className="truncate text-xs text-muted-foreground">{prog.path}</p>
        )}
        {here && (
          <>
            <div className="flex items-center gap-2 text-sm">
              {trail.length > 1 && (
                <Button variant="ghost" size="icon-sm" className="rounded-full" aria-label="Up one folder" onClick={() => setTrail((t) => t.slice(0, -1))}>
                  <ArrowLeft />
                </Button>
              )}
              <span className="truncate font-medium">{here.path}</span>
              <span className="tabular ml-auto text-muted-foreground">{bytes(here.bytes)}</span>
            </div>
            <ul className="flex flex-col gap-1.5">
              {slices(here).map((s, i) => (
                <li key={s.name} className="group grid grid-cols-[minmax(0,12rem)_1fr_4.5rem_2rem] items-center gap-3 text-sm">
                  <button type="button" disabled={!s.node?.children.length} onClick={() => s.node && setTrail((t) => [...t, s.node!])} className="truncate text-left enabled:hover:underline disabled:text-muted-foreground">
                    {s.name}
                  </button>
                  <span className="h-2.5 overflow-hidden rounded-full bg-muted">
                    <span className={i === 0 ? "block h-full rounded-full bg-primary transition-[width] duration-700" : "block h-full rounded-full bg-foreground/70 transition-[width] duration-700"} style={{ width: `${Math.max(1, s.pct)}%` }} />
                  </span>
                  <span className="tabular text-right text-muted-foreground">{bytes(s.bytes)}</span>
                  {s.node ? (
                    <Button variant="ghost" size="icon-sm" className="rounded-full opacity-60 group-hover:opacity-100" aria-label={`Compress ${s.name}`} disabled={!!packing && !packing.p?.done} onClick={() => setToPack(s.node)}>
                      <FileZip />
                    </Button>
                  ) : <span />}
                </li>
              ))}
            </ul>
            {packing && !packing.p?.done && (
              <JobRow
                state="running"
                title={`Compressing ${packing.path}`}
                detail="Compressing"
                actions={
                  <Button variant="outline" size="sm" className="rounded-full" onClick={cancelCompress}>
                    <X /> Cancel
                  </Button>
                }
              />
            )}
            <div className="flex flex-col gap-1 border-t pt-3">
              <p className="text-sm font-medium">Biggest files</p>
              {result!.data.bigFiles.slice(0, 8).map((f) => (
                <div key={f.path} className="flex items-center gap-3 text-sm">
                  <span className="min-w-0 flex-1 truncate text-muted-foreground" title={f.path}>{f.path}</span>
                  <span className="tabular">{bytes(f.bytes)}</span>
                  <Button variant="ghost" size="icon-sm" className="rounded-full" aria-label={`Recycle ${f.path}`} onClick={() => setToRecycle([f.path])}>
                    <Trash />
                  </Button>
                </div>
              ))}
            </div>
          </>
        )}
        {note && <p className="text-sm text-muted-foreground" role="status">{note}</p>}
      </div>
      <RecycleConfirm paths={toRecycle} onClose={() => setToRecycle([])} onDone={(t) => (setToRecycle([]), setNote(t))} />
      <AlertDialog open={!!toPack} onOpenChange={(v) => !v && setToPack(null)}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>{toPack && `Compress ${toPack.path} (${bytes(toPack.bytes)})?`}</AlertDialogTitle>
            <AlertDialogDescription>Windows compresses the files in place. They stay usable; reading them costs some CPU. You can stop it while it runs.</AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel className="rounded-full">Leave it</AlertDialogCancel>
            <AlertDialogAction className="rounded-full" onClick={() => toPack && compress(toPack.path)}>Compress</AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </Panel>
  )
}
