// One tool call in the chat (AI plan 11e): what ran, with what, and its result or refusal. A
// Tune tool asks inline; an Expert tool waits on the Windows permission dialog.
import { CheckCircle, CircleNotch, ShieldCheck, ShieldWarning, XCircle } from "@phosphor-icons/react"
import { Button } from "@/components/ui/button"
import { cn } from "@/lib/utils"
import type { ToolItem } from "./chat"

const short = (v: unknown) => {
  const s = v === undefined ? "" : JSON.stringify(v)
  return !s || s === "{}" ? "" : s.length > 80 ? `${s.slice(0, 79)}…` : s
}

const ICON = {
  running: <CircleNotch className="size-4 text-muted-foreground motion-safe:animate-spin" />,
  ask: <ShieldWarning className="size-4 text-[var(--status-warn,oklch(0.8_0.16_80))]" />,
  uac: <ShieldCheck className="size-4 text-[var(--status-warn,oklch(0.8_0.16_80))]" />,
  done: <CheckCircle className="size-4 text-[var(--status-ok,oklch(0.72_0.17_150))]" />,
  failed: <XCircle className="size-4 text-destructive" />,
}

export function ToolRow({ t, onAnswer }: { t: ToolItem; onAnswer: (allow: boolean) => void }) {
  const args = short(t.args)
  return (
    <div className={cn("rounded-2xl border bg-card/60 text-sm", (t.state === "ask" || t.state === "uac") && "border-[var(--status-warn,oklch(0.8_0.16_80))]/50")}>
      <details className="group">
        <summary className="flex cursor-default list-none items-center gap-2 px-3 py-2 [&::-webkit-details-marker]:hidden">
          {ICON[t.state]}
          <span className="font-mono text-xs">{t.tool}</span>
          {args && <span className="min-w-0 truncate font-mono text-xs text-muted-foreground">{args}</span>}
          {t.result !== undefined && <span className="ml-auto shrink-0 text-xs text-muted-foreground group-open:hidden">Show result</span>}
        </summary>
        {t.result !== undefined && (
          <pre className="mx-3 mb-3 max-h-56 overflow-auto rounded-xl bg-muted/60 p-3 font-mono text-xs leading-relaxed whitespace-pre-wrap break-all">{JSON.stringify(t.result, null, 2)}</pre>
        )}
      </details>
      {t.message && <p className={cn("px-3 pb-2 text-xs", t.state === "failed" ? "text-destructive" : "text-muted-foreground")}>{t.message}</p>}
      {(t.state === "ask" || t.state === "uac") && (
        <dl className="grid grid-cols-[auto_1fr] gap-x-3 gap-y-1 border-t px-3 py-2 text-xs">
          {t.description && (
            <>
              <dt className="text-muted-foreground">Does</dt>
              <dd>{t.description}</dd>
            </>
          )}
          {t.target && (
            <>
              <dt className="text-muted-foreground">Program</dt>
              <dd className="font-mono">{t.target}</dd>
            </>
          )}
          <dt className="text-muted-foreground">With</dt>
          <dd className="font-mono break-all whitespace-pre-wrap">{JSON.stringify(t.args ?? {}, null, 1)}</dd>
        </dl>
      )}
      {t.state === "ask" && (
        <div className="flex flex-wrap items-center gap-2 border-t px-3 py-2">
          <span className="mr-auto text-xs text-muted-foreground">This changes your PC. Allow it?</span>
          <Button size="sm" variant="ghost" className="rounded-full" onClick={() => onAnswer(false)}>
            Deny
          </Button>
          <Button size="sm" className="rounded-full" onClick={() => onAnswer(true)}>
            Allow
          </Button>
        </div>
      )}
      {t.state === "uac" && (
        <div className="flex flex-wrap items-center gap-2 border-t px-3 py-2">
          <span className="mr-auto text-xs text-muted-foreground">An Expert change: answer in the permission window, then Windows asks to confirm.</span>
          <Button size="sm" variant="ghost" className="rounded-full" onClick={() => onAnswer(false)}>
            Deny
          </Button>
        </div>
      )}
    </div>
  )
}
