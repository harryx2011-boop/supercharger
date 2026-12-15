import { useEffect, useState } from "react"
import { openPath } from "@tauri-apps/plugin-opener"
import { hasData, inBrowser, type Res } from "@/lib/api/call"
import { actOnEach, procAction, stillRunning, type AppGroup } from "@/features/taskmgr/procs"
import type { MenuAction, Target } from "./proc-columns"

const VERB: Record<MenuAction["action"], string> = { end: "Ended", trim: "Trimmed", priority: "Set the priority of", affinity: "Set the cores of", open_location: "Opened the folder of" }

export type ProcNote = { text: string; retry?: { t: Target; a: MenuAction } }

/** What a row's action does: End asks first, every action re-checks the app is still running, and an admin-only app offers a retry. */
export function useProcActions(res: Res<AppGroup[]> | null, reload: () => Promise<Res<AppGroup[]>>) {
  const [note, setNote] = useState<ProcNote | null>(null)
  const [ending, setEnding] = useState<Target | null>(null)

  useEffect(() => {
    const retry = note?.retry
    if (!retry || !hasData(res)) return
    if (stillRunning(retry.t.pids, res.data).length < retry.t.pids.length) setNote((n) => (n?.retry === retry ? { text: n.text } : n))
  }, [res, note])

  async function act(t: Target, a: MenuAction, elevated = false) {
    // End task loses unsaved work: it always goes through the confirm first.
    if (a.action === "end" && !elevated && ending !== t) return setEnding(t)
    setEnding(null)
    const fresh = await reload()
    if (!hasData(fresh)) return setNote({ text: `Could not check that ${t.label} is still running, so nothing changed.` })
    const live = stillRunning(t.pids, fresh.data)
    if (!live.length) return setNote({ text: `${t.label} is no longer running.` })
    const pids = a.action === "open_location" ? live.slice(0, 1) : live
    const o = await actOnEach(pids, elevated, (p) => procAction({ pid: p.pid, exe: p.exe, ...a, elevated }))
    if (o.stop) return setNote({ text: o.stop })
    const failed = o.failed.length ? ` ${o.failed.length} could not be changed: ${o.failed[0]}.` : ""
    if (o.needsAdmin.length) setNote({ text: `${t.label} runs as admin, so Windows will ask for permission.${failed}`, retry: { t: { label: t.label, pids: o.needsAdmin }, a } })
    else if (!o.done) setNote({ text: o.failed[0] ?? `Windows refused the change to ${t.label}.` })
    else setNote({ text: `${VERB[a.action]} ${t.label}.${failed}` })
    reload()
  }

  async function openWindowsTaskManager() {
    if (inBrowser()) return setNote({ text: "Opens Windows' Task Manager from the Supercharger window. Shortcut: Ctrl + Shift + Esc." })
    try {
      await openPath("C:\\Windows\\System32\\Taskmgr.exe")
    } catch {
      setNote({ text: "Windows' Task Manager could not be opened from here. Press Ctrl + Shift + Esc." })
    }
  }

  return { note, setNote, ending, setEnding, act, openWindowsTaskManager }
}
