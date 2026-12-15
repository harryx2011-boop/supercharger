// The big-folder rows: each game library or model folder with its size, where it is, a move
// button per other drive (or Move back), and the move's progress while it runs.
import { otherDrives, type Drive } from "@/features/storage/api"
import { bigTarget, KIND, TOOL, type BigFolder, type MoveProgress } from "@/features/storage/big"
import { bytes } from "@/lib/format"
import { Button } from "@/ui/Button"
import { Notice } from "@/ui/Notice"
import { Row } from "@/ui/Row"

type Props = {
  folders: BigFolder[]
  drives: Drive[]
  jobs: Record<string, MoveProgress>
  onMove: (f: BigFolder, target: string) => void
  onBack: (f: BigFolder) => void
}

const path = (p: string) => <span className="font-mono text-12 break-words">{p}</span>

export function BigFolderRows({ folders, drives, jobs, onMove, onBack }: Props) {
  if (!folders.length) return <Notice kind="empty" message="No game libraries or model folders found." />
  return (
    <>
      {folders.map((f) => {
        const job = jobs[f.id]
        const moving = job && !job.done
        const pct = moving && job.totalBytes ? Math.round((job.bytes / job.totalBytes) * 100) : null
        return (
          <Row
            key={f.id}
            title={f.name}
            sentence={
              moving ? (pct === null ? `${bytes(job.bytes)} moved` : `Moving, ${pct}% done`) : f.running ? `Close ${TOOL[f.kind]} to move this folder.` : f.movedFrom ? <>Moved from {path(f.movedFrom)} to {path(f.path)}</> : <>{KIND[f.kind] === f.name ? "" : `${KIND[f.kind]}, `}{path(f.path)}</>
            }
            columns={[{ width: 96, children: <span className="block text-right font-mono text-14 tabular-nums">{bytes(f.bytes)}</span> }]}
            disabled={f.running && !moving}
            control={
              moving ? undefined : f.movedFrom ? (
                <div className="flex w-36 justify-end">
                  <Button disabled={f.running} onClick={() => onBack(f)}>
                    Move back
                  </Button>
                </div>
              ) : (
                <div className="flex w-36 justify-end gap-2">
                  {otherDrives(drives, f.path).map((d) => (
                    <Button key={d.mount} data-move-to={d.mount} disabled={f.running || d.freeBytes < f.bytes} onClick={() => onMove(f, bigTarget(d.mount, f.name))}>
                      Move to {d.mount}
                    </Button>
                  ))}
                </div>
              )
            }
          />
        )
      })}
    </>
  )
}
