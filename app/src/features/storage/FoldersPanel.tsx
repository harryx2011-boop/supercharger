// Move known folders to another drive and back (plan Q71): Windows' own folder relocation,
// known folders only, every move recorded so Move back always works.
import { useState } from "react"
import { ArrowArcLeft, ArrowRight } from "@phosphor-icons/react"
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
import { ListRow } from "@/components/ui/list-row"
import { Panel } from "@/components/ui/panel"
import { useCall, type Res } from "@/lib/api/call"
import { bytes } from "@/lib/format"
import { moveBack, moveFolder, moveTarget, otherDrives, sampleFolders, type Drive, type KnownFolder, type Ok } from "./api"

const NAME: Record<string, string> = { downloads: "Downloads", videos: "Videos", documents: "Documents", pictures: "Pictures", music: "Music", desktop: "Desktop" }

export function FoldersPanel({ drives }: { drives: Drive[] }) {
  const folders = useCall<KnownFolder[]>("storage_known_folders", {}, sampleFolders)
  const [busy, setBusy] = useState<string | null>(null)
  const [note, setNote] = useState<string | null>(null)
  const [moving, setMoving] = useState<{ f: KnownFolder; target: string } | null>(null)

  async function run(id: string, p: Promise<Res<Ok>>) {
    setBusy(id)
    const r = await p
    setBusy(null)
    setNote(r.kind === "unbuilt" ? "Moving folders is not available yet." : r.kind === "error" ? r.message : (r.data.message ?? (r.data.ok ? "Done." : "Windows refused the move.")))
    folders.reload()
  }

  return (
    <Panel title="Move to another drive" description="Frees room on C: without breaking apps that use these folders." action={<SampleMark res={folders.res} />} flush>
      <Resolved res={folders.res} what="your folders" compact>
        {(list) => (
          <div className="divide-y">
            {list.map((f) => (
              <ListRow
                key={f.id}
                title={NAME[f.id] ?? f.id}
                description={f.movedFrom ? `Moved from ${f.movedFrom} to ${f.path}` : f.path}
                meta={bytes(f.bytes)}
                actions={
                  f.movedFrom ? (
                    <Button variant="outline" size="sm" className="rounded-full" disabled={busy === f.id} onClick={() => run(f.id, moveBack(f.id))}>
                      <ArrowArcLeft /> Move back
                    </Button>
                  ) : (
                    otherDrives(drives, f.path)
                      .map((d) => (
                        <Button key={d.mount} variant="outline" size="sm" className="rounded-full" disabled={busy === f.id || d.freeBytes < f.bytes} onClick={() => setMoving({ f, target: moveTarget(d.mount, f.id) })}>
                          <ArrowRight /> {d.mount}
                        </Button>
                      ))
                  )
                }
              />
            ))}
          </div>
        )}
      </Resolved>
      {note && <p className="border-t px-5 py-3 text-sm text-muted-foreground" role="status">{note}</p>}
      <AlertDialog open={!!moving} onOpenChange={(v) => !v && setMoving(null)}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>{moving && `Move ${NAME[moving.f.id] ?? moving.f.id} (${bytes(moving.f.bytes)}) to ${moving.target}?`}</AlertDialogTitle>
            <AlertDialogDescription>Windows moves every file in it and points apps at the new place. Move back puts it where it was.</AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel className="rounded-full">Keep it here</AlertDialogCancel>
            <AlertDialogAction className="rounded-full" onClick={() => moving && run(moving.f.id, moveFolder(moving.f.id, moving.target))}>Move</AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </Panel>
  )
}
