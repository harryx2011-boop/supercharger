// One tool call in the chat: what ran, with what, and its result or refusal. A Tune tool asks
// inline; an Expert tool waits on the Windows permission dialog. The state is a word first.
import { cn } from "@/lib/utils"
import type { ToolItem, ToolState } from "@/features/ai/chat"
import { Button } from "@/ui/Button"

const short = (v: unknown) => {
  const s = v === undefined ? "" : JSON.stringify(v)
  return !s || s === "{}" ? "" : s.length > 80 ? `${s.slice(0, 79)}…` : s
}

const STATE: Record<ToolState, { word: string; tone: string }> = {
  running: { word: "Running", tone: "text-muted-foreground" },
  ask: { word: "Needs your answer", tone: "text-status-warn" },
  uac: { word: "Waiting for Windows", tone: "text-status-warn" },
  done: { word: "Done", tone: "text-status-ok" },
  failed: { word: "Failed", tone: "text-destructive" },
}

export function ToolRow({ t, onAnswer }: { t: ToolItem; onAnswer: (allow: boolean) => void }) {
  const args = short(t.args)
  const { word, tone } = STATE[t.state]
  const asking = t.state === "ask" || t.state === "uac"
  return (
    <div className="border-b border-border text-14">
      <details className="group">
        <summary className="focus-ring flex min-h-11 cursor-default list-none items-center gap-3 py-2 [&::-webkit-details-marker]:hidden">
          <span className={cn("shrink-0 font-medium", tone)}>{word}</span>
          <span className="font-mono text-12">{t.tool}</span>
          {args && <span className="min-w-0 truncate font-mono text-12 text-muted-foreground">{args}</span>}
          {t.result !== undefined && <span className="ml-auto shrink-0 text-muted-foreground group-open:hidden">Show result</span>}
        </summary>
        {t.result !== undefined && (
          <pre className="mb-3 max-h-56 overflow-auto rounded-sm bg-card p-3 font-mono text-12 leading-relaxed whitespace-pre-wrap break-all">{JSON.stringify(t.result, null, 2)}</pre>
        )}
      </details>
      {t.message && <p className={cn("pb-2", t.state === "failed" ? "text-destructive" : "text-muted-foreground")}>{t.message}</p>}
      {asking && (
        <dl className="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1 border-t border-border py-3">
          {t.description && (
            <>
              <dt className="text-muted-foreground">Does</dt>
              <dd>{t.description}</dd>
            </>
          )}
          {t.target && (
            <>
              <dt className="text-muted-foreground">Program</dt>
              <dd className="font-mono text-12">{t.target}</dd>
            </>
          )}
          <dt className="text-muted-foreground">With</dt>
          <dd className="font-mono text-12 break-all whitespace-pre-wrap">{JSON.stringify(t.args ?? {}, null, 1)}</dd>
        </dl>
      )}
      {t.state === "ask" && (
        <div className="flex flex-wrap items-center gap-2 border-t border-border py-3">
          <span className="mr-auto text-muted-foreground">This changes your PC. Allow it?</span>
          <Button variant="text" onClick={() => onAnswer(false)}>
            Deny
          </Button>
          <Button variant="action" onClick={() => onAnswer(true)}>
            Allow
          </Button>
        </div>
      )}
      {t.state === "uac" && (
        <div className="flex flex-wrap items-center gap-2 border-t border-border py-3">
          <span className="mr-auto text-muted-foreground">An Expert change: answer in the permission window, then Windows asks to confirm.</span>
          <Button variant="text" onClick={() => onAnswer(false)}>
            Deny
          </Button>
        </div>
      )}
    </div>
  )
}
