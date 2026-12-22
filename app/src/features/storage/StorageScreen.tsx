// Storage tab (plan Q71, Q89): quick totals on open (drives, junk, Recycle Bin), then the deep
// tools on demand: big game and model folders (v0.3 goal 8), space map + big files, duplicates,
// junk cleanup, folder moves, compression.
import { useState } from "react"
import { Broom, HardDrives } from "@phosphor-icons/react"
import { Resolved, SampleMark } from "@/components/res-state"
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
import { Checkbox } from "@/components/ui/checkbox"
import { Panel } from "@/components/ui/panel"
import { useCall } from "@/lib/api/call"
import { bytes } from "@/lib/format"
import { clean, defaultJunk, RECYCLE_BIN, sampleOverview, type Overview } from "./api"
import { BigFoldersPanel } from "./BigFoldersPanel"
import { DupesPanel } from "./DupesPanel"
import { FoldersPanel } from "./FoldersPanel"
import { SpaceMap } from "./SpaceMap"

export function StorageScreen() {
  const ov = useCall<Overview>("storage_overview", {}, sampleOverview)
  return (
    <Resolved res={ov.res} what="your drives">
      {(o) => (
        <div className="flex flex-col gap-6">
          <section aria-label="Drives" className="grid gap-4 md:grid-cols-2 xl:grid-cols-3">
            {o.drives.map((d) => {
              const pct = ((d.totalBytes - d.freeBytes) / d.totalBytes) * 100
              return (
                <div key={d.mount} className="flex flex-col gap-3 rounded-3xl border bg-card p-6">
                  <p className="flex items-center gap-2 text-sm text-muted-foreground">
                    <HardDrives className="size-4" /> {d.mount} {d.label} · {d.fs}
                    <span className="ml-auto"><SampleMark res={ov.res} /></span>
                  </p>
                  <p className="tabular text-3xl font-semibold tracking-tight">
                    {bytes(d.freeBytes)} <span className="text-base font-normal text-muted-foreground">free of {bytes(d.totalBytes)}</span>
                  </p>
                  <div className="h-3 overflow-hidden rounded-full bg-muted">
                    <div className={pct > 90 ? "h-full rounded-full bg-destructive" : "h-full rounded-full bg-foreground/80"} style={{ width: `${pct}%` }} />
                  </div>
                </div>
              )
            })}
          </section>
          <BigFoldersPanel drives={o.drives} />
          <div className="grid items-start gap-4 xl:grid-cols-2">
            {/* Two balanced columns: the scan-driven tools left, the instant ones right. */}
            <div className="flex flex-col gap-4">
              <SpaceMap drives={o.drives} />
              <FoldersPanel drives={o.drives} />
            </div>
            <div className="flex flex-col gap-4">
              <JunkPanel o={o} sample={ov.res?.kind === "sample"} onCleaned={ov.reload} />
              <DupesPanel root={o.drives[0]?.mount ?? "C:"} />
            </div>
          </div>
        </div>
      )}
    </Resolved>
  )
}

function JunkPanel({ o, sample, onCleaned }: { o: Overview; sample: boolean; onCleaned: () => void }) {
  const [picked, setPicked] = useState<Set<string>>(() => defaultJunk(o.junk))
  const [confirm, setConfirm] = useState(false)
  const [note, setNote] = useState<string | null>(null)
  const total = o.junk.filter((j) => picked.has(j.id)).reduce((a, j) => a + j.bytes, 0)
  const admin = o.junk.some((j) => picked.has(j.id) && j.needsAdmin)
  const bin = picked.has(RECYCLE_BIN) ? o.junk.find((j) => j.id === RECYCLE_BIN) : undefined
  const flip = (id: string, on: boolean) =>
    setPicked((s) => {
      const n = new Set(s)
      if (on) n.add(id)
      else n.delete(id)
      return n
    })

  async function run() {
    const r = await clean([...picked])
    if (r.kind === "unbuilt") return setNote("Cleanup is not available yet.")
    if (r.kind === "error") return setNote(r.message)
    setNote(r.kind === "sample" ? "Sample: nothing was deleted." : `Freed ${bytes(r.data.freedBytes)}${r.data.failed.length ? `; ${r.data.failed.length} could not be cleaned` : ""}.`)
    onCleaned()
  }

  return (
    <Panel
      title="Junk cleanup"
      description={`The Recycle Bin holds ${bytes(o.recycleBinBytes)}.`}
      action={sample && <SampleMark res={{ kind: "sample" }} />}
      footer={
        <div className="flex w-full items-center gap-3">
          <span className="tabular text-sm text-muted-foreground">{bytes(total)} ticked</span>
          <Button className="ml-auto rounded-full" disabled={!picked.size} onClick={() => setConfirm(true)}>
            <Broom /> Clean
          </Button>
        </div>
      }
    >
      <div className="flex flex-col gap-2">
        {o.junk.map((j) => (
          <label key={j.id} className="flex items-center gap-3 text-sm">
            <Checkbox checked={picked.has(j.id)} onCheckedChange={(v) => flip(j.id, v === true)} />
            <span className="min-w-0 flex-1">
              {j.name} <span className="text-xs text-muted-foreground">· {j.detail}{j.needsAdmin ? " · needs admin" : ""}</span>
            </span>
            <span className="tabular text-muted-foreground">{bytes(j.bytes)}</span>
          </label>
        ))}
        {note && <p className="pt-1 text-sm text-muted-foreground" role="status">{note}</p>}
      </div>
      <AlertDialog open={confirm} onOpenChange={setConfirm}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>Delete {bytes(total)} of junk?</AlertDialogTitle>
            <AlertDialogDescription>
              These are caches and leftovers that Windows and apps rebuild when needed. They are deleted, not moved to the Recycle Bin.{admin ? " Windows will ask for permission for the system parts." : ""}
            </AlertDialogDescription>
            {bin && <p className="text-sm font-medium text-destructive">Empties the Recycle Bin: the {bytes(bin.bytes)} in it cannot be restored.</p>}
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel className="rounded-full">Cancel</AlertDialogCancel>
            <AlertDialogAction className="rounded-full" onClick={run}>Clean</AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </Panel>
  )
}
