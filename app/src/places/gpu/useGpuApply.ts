import { useState } from "react"
import { invoke } from "@tauri-apps/api/core"
import { inBrowser } from "@/lib/api/call"
import { exclusive, readApply, type ApplyAction, type ApplyReply, type ApplyResult } from "@/features/gpu/apply"
import { actionsFor, afterApplied, emptyEdits, type Edits } from "./queue"

/** One elevated write. In the browser build nothing is written: the answer is the sample line other places use. */
export const runAction = (action: ApplyAction): Promise<ApplyResult> =>
  exclusive(async () => {
    if (inBrowser()) return { ok: true, text: "Sample: nothing changed on your PC." }
    try {
      return readApply(await invoke<ApplyReply>("apply_gpu", { action }))
    } catch (e) {
      return { ok: false, text: `Not applied: ${String(e)}` }
    }
  })

/** The waiting edits of the GPU place and the one Apply that sends them, a part at a time, stopping at the first that fails. */
export function useGpuApply(onApplied: () => void) {
  const [edits, setEdits] = useState<Edits>(emptyEdits)
  const [result, setResult] = useState<ApplyResult | null>(null)
  const [busy, setBusy] = useState(false)

  async function run(actions: ApplyAction[], from: Edits) {
    setBusy(true)
    setResult(null)
    let left = from
    let any = false
    for (const a of actions) {
      const r = await runAction(a)
      setResult(r)
      if (!r.ok) break
      any = true
      left = afterApplied(left, a)
      setEdits(left)
    }
    setBusy(false)
    if (any) onApplied()
  }

  return {
    edits,
    setEdits,
    result,
    busy,
    apply: () => run(actionsFor(edits), edits),
    reset: () => run([{ kind: "reset" }], edits),
    discard: () => {
      setEdits(emptyEdits)
      setResult(null)
    },
  }
}
