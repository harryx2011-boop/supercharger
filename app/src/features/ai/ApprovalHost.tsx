// Agent approval dialog (plan 2026-11-09-v0.3, threat model R12), mounted once in App.tsx. An
// agent (or the built-in AI's Expert tool) asked to change something; the user reads what the tool
// does and the exact arguments, shown as quoted data, and answers. Allowing an Expert change asks
// Windows to confirm. A new request is not clickable at once (approvals.ts), so a double-click
// cannot allow one the user never read; requests already waiting when the window opens are read too.
import { useEffect, useState } from "react"
import { listen } from "@tauri-apps/api/event"
import { ShieldCheck } from "@phosphor-icons/react"
import { AlertDialog, AlertDialogContent, AlertDialogDescription, AlertDialogFooter, AlertDialogHeader, AlertDialogTitle } from "@/components/ui/alert-dialog"
import { Button } from "@/components/ui/button"
import { call, inBrowser } from "@/lib/api/call"
import { failText } from "@/lib/api/reply"
import { AGENT_NAMES, type Approval, type Ok } from "./api"
import { ARM_MS, armed, dropById, enqueue } from "./approvals"

const pretty = (json: string) => {
  try {
    return JSON.stringify(JSON.parse(json), null, 2)
  } catch {
    return json
  }
}

export function ApprovalHost() {
  const [queue, setQueue] = useState<Approval[]>([])
  const [busy, setBusy] = useState(false)
  const [msg, setMsg] = useState<string | null>(null)
  const [shown, setShown] = useState({ id: "", at: 0 })
  const [, setNow] = useState(0)

  useEffect(() => {
    if (inBrowser()) return
    void call<Approval[]>("approvals_pending").then((r) => r.kind === "live" && setQueue((q) => enqueue(q, r.data)))
    const un = listen<Approval>("approval-request", (e) => setQueue((q) => enqueue(q, [e.payload])))
    const tick = setInterval(() => setQueue((q) => dropById(q, "", Date.now())), 1000)
    return () => {
      clearInterval(tick)
      void un.then((f) => f())
    }
  }, [])

  const a = queue[0]

  useEffect(() => {
    if (!a || shown.id === a.id) return
    setShown({ id: a.id, at: Date.now() })
    setMsg(null)
    const t = setTimeout(() => setNow(Date.now()), ARM_MS)
    return () => clearTimeout(t)
  }, [a, shown.id])
  const ready = !!a && shown.id === a.id && armed(shown.at, Date.now())

  async function answer(allow: boolean) {
    if (!a || !ready) return
    const id = a.id
    setBusy(true)
    setMsg(null)
    const r = await call<Ok>("approval_answer", { id, allow })
    setBusy(false)
    if (r.kind === "live" && !r.data.ok) return setMsg(failText(r.data.message, "That answer did not go through."))
    if (r.kind === "error") return setMsg(failText(r.message, "That answer did not go through."))
    setQueue((q) => dropById(q, id, Date.now()))
  }

  const who = a ? (AGENT_NAMES[a.agent] ?? "An agent") : ""

  return (
    <AlertDialog open={!!a}>
      {a && (
        <AlertDialogContent key={a.id} className="sm:max-w-lg">
          <AlertDialogHeader>
            <AlertDialogTitle>Allow This Change?</AlertDialogTitle>
            <AlertDialogDescription>
              {who} wants to run <span className="font-mono text-foreground">{a.tool}</span>. {a.description}
            </AlertDialogDescription>
          </AlertDialogHeader>
          <div className="flex flex-col gap-2">
            <p className="text-xs text-muted-foreground">With these settings, exactly as {who} sent them:</p>
            <pre className="max-h-56 overflow-auto rounded-xl border bg-muted/60 p-3 font-mono text-xs leading-relaxed whitespace-pre-wrap break-all">{pretty(a.argsJson)}</pre>
            {a.expert && (
              <p className="flex items-center gap-2 text-xs text-muted-foreground">
                <ShieldCheck className="size-4 shrink-0" /> An Expert change: Windows asks you to confirm after you allow it.
              </p>
            )}
            {queue.length > 1 && <p className="text-xs text-muted-foreground">{queue.length - 1} more waiting after this one.</p>}
            {msg && <p className="text-xs text-destructive">{msg}</p>}
          </div>
          <AlertDialogFooter>
            <Button variant="outline" className="rounded-full" disabled={busy || !ready} onClick={() => answer(false)}>
              Deny
            </Button>
            <Button className="rounded-full" disabled={busy || !ready} onClick={() => answer(true)}>
              {busy ? "Waiting for permission…" : "Allow"}
            </Button>
          </AlertDialogFooter>
        </AlertDialogContent>
      )}
    </AlertDialog>
  )
}
