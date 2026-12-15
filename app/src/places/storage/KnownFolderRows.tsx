// Known folders (Downloads, Videos, ...) with a move per other drive, or Move back once moved.
import { moveTarget, otherDrives, type Drive, type KnownFolder } from "@/features/storage/api"
import { bytes } from "@/lib/format"
import { Button } from "@/ui/Button"
import { Row } from "@/ui/Row"

export const FOLDER_NAME: Record<string, string> = { downloads: "Downloads", videos: "Videos", documents: "Documents", pictures: "Pictures", music: "Music", desktop: "Desktop" }

type Props = {
  folders: KnownFolder[]
  drives: Drive[]
  busy: string | null
  onMove: (f: KnownFolder, target: string) => void
  onBack: (f: KnownFolder) => void
}

const path = (p: string) => <span className="font-mono text-12 break-words">{p}</span>

export function KnownFolderRows({ folders, drives, busy, onMove, onBack }: Props) {
  return (
    <>
      {folders.map((f) => (
        <Row
          key={f.id}
          title={FOLDER_NAME[f.id] ?? f.id}
          sentence={f.movedFrom ? <>Moved from {path(f.movedFrom)} to {path(f.path)}</> : path(f.path)}
          columns={[{ width: 96, children: <span className="block text-right font-mono text-14 tabular-nums">{bytes(f.bytes)}</span> }]}
          control={
            f.movedFrom ? (
              <div className="flex w-36 justify-end">
                <Button disabled={busy === f.id} onClick={() => onBack(f)}>
                  Move back
                </Button>
              </div>
            ) : (
              <div className="flex w-36 justify-end gap-2">
                {otherDrives(drives, f.path).map((d) => (
                  <Button key={d.mount} disabled={busy === f.id || d.freeBytes < f.bytes} onClick={() => onMove(f, moveTarget(d.mount, f.id))}>
                    Move to {d.mount}
                  </Button>
                ))}
              </div>
            )
          }
        />
      ))}
    </>
  )
}
