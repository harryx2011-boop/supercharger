// Move to another drive: game libraries and AI model folders (moved through each tool's own
// setting, or a link, with a one-click move back) and Windows' known folders. Each move is
// described before it runs; a running move keeps its progress when Harry leaves the tab.
import { useState, useSyncExternalStore, type ReactNode } from "react"
import { moveBack, moveFolder, sampleFolders, type Drive, type KnownFolder, type Ok } from "@/features/storage/api"
import { bigMove, bigMoveBack, moveAsk, moveBackAsk, sampleBig, type BigFolder, type MoveProgress } from "@/features/storage/big"
import { moveJobs } from "@/features/storage/moveJobs"
import { useCall, type Res } from "@/lib/api/call"
import { bytes } from "@/lib/format"
import { Notice } from "@/ui/Notice"
import { RowSkeleton } from "@/ui/RowSkeleton"
import { Section } from "@/ui/Section"
import { BigFolderRows } from "./BigFolderRows"
import { InlineConfirm } from "./InlineConfirm"
import { FOLDER_NAME, KnownFolderRows } from "./KnownFolderRows"

type Ask = { title: string; body: string; confirm: string; cancel: string; run: () => void }

const failed = (r: Res<unknown>) => (r.kind === "error" ? r.message : r.kind === "unbuilt" ? "This is not available yet." : null)

export function MoveTab({ drives }: { drives: Drive[] }) {
  const big = useCall<BigFolder[]>("storage_big_folders", {}, sampleBig)
  const known = useCall<KnownFolder[]>("storage_known_folders", {}, sampleFolders)
  const { jobs, note } = useSyncExternalStore(moveJobs.subscribe, moveJobs.get)
  const [ask, setAsk] = useState<Ask | null>(null)
  const [busy, setBusy] = useState<string | null>(null)
  const [knownNote, setKnownNote] = useState<string | null>(null)

  async function start(f: BigFolder, go: typeof bigMoveBack) {
    setAsk(null)
    if (!moveJobs.tryStart(f.id)) return moveJobs.note(`${f.name} is still moving.`)
    const s = await go(f.id, (p: MoveProgress) => {
      if (!p.done) return moveJobs.progress(f.id, p)
      moveJobs.progress(f.id, p, p.message ?? (p.ok === false ? `${f.name} could not be moved.` : `${f.name} is moved.`))
      void big.reload()
    }, f.bytes)
    if (!s.ok) moveJobs.progress(f.id, { done: true, bytes: 0, ok: false } as MoveProgress, s.res.kind === "unbuilt" ? "Moving big folders is not available yet." : s.res.kind === "error" ? s.res.message : "The move did not start.")
  }

  async function moveKnown(id: string, p: Promise<Res<Ok>>) {
    setAsk(null)
    setBusy(id)
    const r = await p
    setBusy(null)
    setKnownNote(failed(r) ?? (r.kind === "live" || r.kind === "sample" ? (r.data.message ?? (r.data.ok ? "Done." : "Windows refused the move.")) : null))
    void known.reload()
  }

  const askBig = (f: BigFolder, target: string) => {
    const a = moveAsk(f, target)
    setAsk({ ...a, cancel: "Keep it here", run: () => void start(f, (id, on, total) => bigMove(id, target, on, total)) })
  }
  const askBigBack = (f: BigFolder) => setAsk({ ...moveBackAsk(f), cancel: "Leave it", run: () => void start(f, bigMoveBack) })
  const askKnown = (f: KnownFolder, target: string) =>
    setAsk({
      title: `Move ${FOLDER_NAME[f.id] ?? f.id} (${bytes(f.bytes)}) to ${target}?`,
      body: "Windows moves every file in it and points apps at the new place. Move back puts it where it was.",
      confirm: "Move",
      cancel: "Keep it here",
      run: () => void moveKnown(f.id, moveFolder(f.id, target)),
    })

  const section = <T,>(res: Res<T> | null, what: string, render: (d: T) => ReactNode, retry: () => void) =>
    !res ? <RowSkeleton count={2} /> : res.kind === "live" || res.kind === "sample" ? render(res.data) : <Notice kind="error" message={failed(res) ?? `Could not read ${what}.`} action={{ label: "Retry", onClick: retry }} />

  return (
    <div className="flex flex-col gap-8">
      {ask && <InlineConfirm title={ask.title} body={ask.body} confirm={ask.confirm} cancel={ask.cancel} onConfirm={ask.run} onCancel={() => setAsk(null)} />}
      <Section title="Game libraries and AI models">
        {section(big.res, "game and model folders", (folders) => <BigFolderRows folders={folders} drives={drives} jobs={jobs} onMove={askBig} onBack={askBigBack} />, () => void big.reload())}
        {note && <Notice kind="empty" message={note} />}
      </Section>
      <Section title="Your folders">
        {section(known.res, "your folders", (folders) => <KnownFolderRows folders={folders} drives={drives} busy={busy} onMove={askKnown} onBack={(f) => void moveKnown(f.id, moveBack(f.id))} />, () => void known.reload())}
        {knownNote && <Notice kind="empty" message={knownNote} />}
      </Section>
    </div>
  )
}
