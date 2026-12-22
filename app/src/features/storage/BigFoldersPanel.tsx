// Big folders in Storage (plan 2026-11-09-v0.3, goal 8): game libraries and AI model folders,
// each move shown first, its progress while it runs, and a one-click move back.
import { useState, useSyncExternalStore } from "react"
import { ConfirmDialog, type Ask } from "@/components/confirm-dialog"
import { Focusable } from "@/components/focusable"
import { Resolved, SampleMark } from "@/components/res-state"
import { Panel } from "@/components/ui/panel"
import { useCall } from "@/lib/api/call"
import type { Drive } from "./api"
import { bigMove, bigMoveBack, moveAsk, moveBackAsk, sampleBig, type BigFolder, type MoveProgress } from "./big"
import { BigFolderList } from "./BigFolderList"
import { moveJobs } from "./moveJobs"

type Pending = { ask: Ask; run: () => void }

export function BigFoldersPanel({ drives }: { drives: Drive[] }) {
  const list = useCall<BigFolder[]>("storage_big_folders", {}, sampleBig)
  const { jobs, note } = useSyncExternalStore(moveJobs.subscribe, moveJobs.get)
  const [pending, setPending] = useState<Pending | null>(null)

  async function start(f: BigFolder, go: typeof bigMoveBack) {
    setPending(null)
    if (!moveJobs.tryStart(f.id)) return moveJobs.note(`${f.name} is still moving.`)
    const s = await go(f.id, (p: MoveProgress) => {
      if (!p.done) return moveJobs.progress(f.id, p)
      moveJobs.progress(f.id, p, p.message ?? (p.ok === false ? `${f.name} could not be moved.` : `${f.name} is moved.`))
      list.reload()
    }, f.bytes)
    if (!s.ok) {
      moveJobs.progress(f.id, { done: true, bytes: 0, ok: false } as MoveProgress, s.res.kind === "unbuilt" ? "Moving big folders is not available yet." : s.res.kind === "error" ? s.res.message : "The move did not start.")
    }
  }

  const askMove = (f: BigFolder, target: string) => setPending({ ask: moveAsk(f, target), run: () => start(f, (id, on, total) => bigMove(id, target, on, total)) })
  const askBack = (f: BigFolder) => setPending({ ask: moveBackAsk(f), run: () => start(f, bigMoveBack) })

  return (
    <Focusable id="big">
      <Panel title="Game libraries and AI models" description="The biggest folders on your PC, moved to another drive without breaking the apps that use them." action={<SampleMark res={list.res} />} flush>
        <Resolved res={list.res} what="game and model folders" compact>
          {(folders) => <BigFolderList folders={folders} drives={drives} jobs={jobs} onMove={askMove} onBack={askBack} />}
        </Resolved>
        {note && <p className="border-t px-5 py-3 text-sm text-muted-foreground" role="status">{note}</p>}
      </Panel>
      <ConfirmDialog ask={pending?.ask ?? null} onCancel={() => setPending(null)} onConfirm={() => pending?.run()} />
    </Focusable>
  )
}
