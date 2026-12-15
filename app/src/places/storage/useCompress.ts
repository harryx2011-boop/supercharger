// Compressing one folder in place, as state: the folder, the job (so Cancel can stop it) and the
// note that says how it ended. Windows compresses the files where they are; nothing is moved.
import { useRef, useState } from "react"
import { storageCompress } from "@/features/storage/api"
import { compressNote } from "@/features/storage/tree"
import { call } from "@/lib/api/call"

export function useCompress() {
  const [path, setPath] = useState<string | null>(null)
  const [note, setNote] = useState<string | null>(null)
  const job = useRef<{ jobId: string; stop: () => void } | null>(null)

  async function start(target: string) {
    setPath(target)
    setNote(null)
    const j = await storageCompress(target, true, (p) => {
      if (!p.done) return
      job.current = null
      setPath(null)
      setNote(compressNote(target, p))
    })
    if (!j.ok) {
      setPath(null)
      return setNote(j.res.kind === "unbuilt" ? "Compression is not available yet." : "Compression could not start.")
    }
    job.current = { jobId: j.jobId, stop: j.stop }
  }

  async function cancel() {
    const j = job.current
    if (!j) return
    job.current = null
    await call("storage_scan_result", { jobId: j.jobId, cancel: true })
    j.stop()
    setPath(null)
    setNote("Compression stopped. Folders it already finished stay compressed.")
  }

  return { path, note, start, cancel }
}
