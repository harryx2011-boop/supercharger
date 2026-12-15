// Biggest folders: the scan's tree as ruled rows, biggest first, each a share of the folder you
// are in. Open goes one level down; Compress shrinks a folder in place. The biggest files under
// the folders can go to the Recycle Bin after a confirm. All of it reads the card's one scan.
import { useState } from "react"
import { ArrowLeft } from "@phosphor-icons/react"
import { recycle } from "@/features/storage/api"
import type { ScanState } from "@/features/storage/scanStore"
import { slices, type TreeNode } from "@/features/storage/tree"
import { bytes } from "@/lib/format"
import { Button } from "@/ui/Button"
import { Notice } from "@/ui/Notice"
import { Row } from "@/ui/Row"
import { RowSkeleton } from "@/ui/RowSkeleton"
import { Section } from "@/ui/Section"
import { InlineConfirm } from "./InlineConfirm"
import { useCompress } from "./useCompress"

type Props = { scan: ScanState; onRescan: () => void }

const size = (b: number) => <span className="block text-right font-mono text-14 tabular-nums">{bytes(b)}</span>

export function FoldersTab({ scan, onRescan }: Props) {
  const [trail, setTrail] = useState<TreeNode[]>([])
  const [toPack, setToPack] = useState<TreeNode | null>(null)
  const [toRecycle, setToRecycle] = useState<string | null>(null)
  const [note, setNote] = useState<string | null>(null)
  const pack = useCompress()
  const root = scan.result?.tree
  const here = trail.length ? trail[trail.length - 1] : root

  if (scan.phase === "error") return <Notice kind="error" message="The scan did not finish, so the folders cannot be listed." action={{ label: "Retry", onClick: onRescan }} />
  if (!root || !here) {
    if (scan.phase === "cancelled") return <Notice kind="empty" message="Scan cancelled." action={{ label: "Scan again", onClick: onRescan }} />
    return <RowSkeleton />
  }

  async function recycleOne(path: string) {
    setToRecycle(null)
    const r = await recycle([path])
    setNote(r.kind === "live" || r.kind === "sample" ? `${r.data.recycled} moved to the Recycle Bin${r.data.failed.length ? `, ${r.data.failed.length} could not be moved` : ""}.` : r.kind === "unbuilt" ? "Removing files is not available yet." : r.message)
  }

  return (
    <div className="flex flex-col gap-8">
      <div>
        {trail.length > 0 && (
          <div className="flex items-center gap-3 border-b border-border px-3 py-2">
            <Button variant="text" className="-ml-3" onClick={() => setTrail(trail.slice(0, -1))}>
              <ArrowLeft aria-hidden className="size-4" />
              Back
            </Button>
            <span className="min-w-0 truncate font-mono text-12 text-muted-foreground" title={here.path}>
              {here.path}
            </span>
          </div>
        )}
        {toPack && (
          <InlineConfirm
            title={`Compress ${toPack.path} (${bytes(toPack.bytes)})?`}
            body="Windows compresses the files in place. They stay usable; reading them costs some CPU. You can stop it while it runs."
            confirm="Compress"
            onConfirm={() => (void pack.start(toPack.path), setToPack(null))}
            onCancel={() => setToPack(null)}
          />
        )}
        {pack.path && <Notice kind="empty" message={`Compressing ${pack.path}`} action={{ label: "Cancel", onClick: () => void pack.cancel() }} />}
        {slices(here).map((s) => (
          <Row
            key={s.name}
            title={s.name}
            sentence={s.node ? `${s.pct}% of ${here.name}` : `Smaller folders and loose files, ${s.pct}% of ${here.name}`}
            columns={[{ width: 96, children: size(s.bytes) }]}
            control={
              s.node ? (
                <div className="flex w-52 justify-end gap-2">
                  {s.node.children.length > 0 && <Button onClick={() => setTrail([...trail, s.node!])}>Open</Button>}
                  <Button variant="text" disabled={!!pack.path} onClick={() => setToPack(s.node)}>
                    Compress
                  </Button>
                </div>
              ) : (
                <div className="w-52" />
              )
            }
          />
        ))}
        {(pack.note || note) && <Notice kind="empty" message={pack.note ?? note} />}
      </div>
      {scan.result!.bigFiles.length > 0 && (
        <Section title="Biggest files">
          {toRecycle && (
            <InlineConfirm
              title={`Move ${toRecycle} to the Recycle Bin?`}
              body="You can restore it from the Recycle Bin until you empty it."
              confirm="Recycle"
              cancel="Keep it"
              onConfirm={() => void recycleOne(toRecycle)}
              onCancel={() => setToRecycle(null)}
            />
          )}
          {scan.result!.bigFiles.slice(0, 8).map((f) => (
            <Row
              key={f.path}
              title={<span className="block truncate font-mono text-14">{f.path}</span>}
              sentence={`Changed ${String(f.modified).slice(0, 10)}`}
              columns={[{ width: 96, children: size(f.bytes) }]}
              control={<div className="flex w-52 justify-end"><Button onClick={() => setToRecycle(f.path)}>Recycle</Button></div>}
            />
          ))}
        </Section>
      )}
    </div>
  )
}
