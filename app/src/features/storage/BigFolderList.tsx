// The big-folder rows: each game library or model folder with its size, where it is, a move
// button per other drive (or Move back), and the move's progress while it runs.
import { ArrowArcLeft, ArrowRight, Brain, GameController } from "@phosphor-icons/react"
import { Button } from "@/components/ui/button"
import { JobRow } from "@/components/ui/job-row"
import { ListRow } from "@/components/ui/list-row"
import { bytes } from "@/lib/format"
import { otherDrives, type Drive } from "./api"
import { bigTarget, KIND, TOOL, type BigFolder, type MoveProgress } from "./big"

type Props = { folders: BigFolder[]; drives: Drive[]; jobs: Record<string, MoveProgress>; onMove: (f: BigFolder, target: string) => void; onBack: (f: BigFolder) => void }

const GAMES = new Set(["steam", "epic"])

export function BigFolderList({ folders, drives, jobs, onMove, onBack }: Props) {
  if (!folders.length) return <p className="px-5 py-6 text-sm text-muted-foreground">No game libraries or model folders found.</p>
  return (
    <div className="divide-y">
      {folders.map((f) => {
        const job = jobs[f.id]
        const Icon = GAMES.has(f.kind) ? GameController : Brain
        if (job && !job.done)
          return (
            <JobRow
              key={f.id}
              className="px-5"
              title={f.name}
              state="running"
              progress={job.totalBytes ? (job.bytes / job.totalBytes) * 100 : undefined}
              detail={job.totalBytes ? undefined : `${bytes(job.bytes)} moved`}
              progressLabel={`Moving ${f.name}`}
            />
          )
        return (
          <ListRow
            key={f.id}
            className="px-5"
            media={<Icon />}
            title={f.name}
            description={
              f.running
                ? `Close ${TOOL[f.kind]} to move this folder.`
                : `${KIND[f.kind] === f.name ? "" : `${KIND[f.kind]} · `}${f.movedFrom ? `Moved from ${f.movedFrom} to ${f.path}` : f.path}`
            }
            meta={bytes(f.bytes)}
            actions={
              f.movedFrom ? (
                <Button variant="outline" size="sm" className="rounded-full" disabled={f.running} onClick={() => onBack(f)}>
                  <ArrowArcLeft /> Move back
                </Button>
              ) : (
                otherDrives(drives, f.path).map((d) => (
                  <Button
                    key={d.mount}
                    variant="outline"
                    size="sm"
                    className="rounded-full"
                    data-move-to={d.mount}
                    disabled={f.running || d.freeBytes < f.bytes}
                    onClick={() => onMove(f, bigTarget(d.mount, f.name))}
                  >
                    <ArrowRight /> {d.mount}
                  </Button>
                ))
              )
            }
          />
        )
      })}
    </div>
  )
}
