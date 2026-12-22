// The registry side panel (v0.5 B5, Faceplate): every step a tweak takes, where it lands, the
// value before and after, its trade-offs and its source. Docked beside the cards on wide
// windows; inside a sheet on narrow ones (TweaksScreen decides).
import { ArrowSquareOut, X } from "@phosphor-icons/react"
import { openUrl } from "@tauri-apps/plugin-opener"
import { IconButton } from "@/components/ui/icon-button"
import { inBrowser } from "@/lib/api/call"
import type { Step, Tweak } from "./queue"

const KIND: Record<Step["kind"], string> = { registry: "Registry", service: "Service", power: "Power setting", plan: "Power plan", task: "Scheduled task" }

function StepItem({ s }: { s: Step }) {
  return (
    <li className="grid gap-1 border-t py-3 first:border-t-0">
      <span className="module-label">{KIND[s.kind]}</span>
      <code className="font-mono text-xs break-all text-muted-foreground">{s.target}</code>
      <span className="flex flex-wrap items-baseline gap-x-2 font-mono text-[13px]">
        <span className="break-all">{s.name}</span>
        <span className="tabular text-muted-foreground">{s.from}</span>
        <span className="text-muted-foreground" aria-label="becomes">→</span>
        <span className="tabular text-primary">{s.to}</span>
      </span>
    </li>
  )
}

export function StepsPanel({ t, onClose, showClose = true }: { t: Tweak; onClose: () => void; showClose?: boolean }) {
  const steps = t.steps ?? []
  const source = () => (inBrowser() ? window.open(t.source, "_blank", "noopener") : openUrl(t.source))
  const notes = [...t.costs, ...(t.needsReboot && !t.costs.includes("Needs reboot") ? ["Needs a restart"] : []), ...(t.needsAdmin ? ["Asks for admin rights"] : [])]
  return (
    <div className="flex flex-col gap-4 p-5">
      <header className="flex items-start gap-3">
        <div className="min-w-0 flex-1">
          <p className="module-label">Steps · {steps.length}</p>
          <h2 className="mt-1.5 text-base leading-snug font-semibold">{t.name}</h2>
        </div>
        {showClose && <IconButton label="Close steps" icon={<X />} variant="ghost" className="rounded-full" onClick={onClose} />}
      </header>
      <p className="text-sm text-muted-foreground">{t.what}</p>
      {steps.length ? (
        <ul>
          {steps.map((s, i) => (
            <StepItem key={i} s={s} />
          ))}
        </ul>
      ) : (
        <p className="text-sm text-muted-foreground">This build did not send the steps for this tweak.</p>
      )}
      {notes.length > 0 && (
        <section className="grid gap-1.5">
          <h3 className="module-label">Trade-offs</h3>
          <ul className="grid gap-1 text-sm">
            {notes.map((n) => (
              <li key={n} className={n === "Less security" ? "text-destructive" : undefined}>
                {n}
              </li>
            ))}
          </ul>
        </section>
      )}
      {t.source && (
        <button type="button" onClick={source} className="press flex items-center gap-1.5 self-start text-sm font-semibold text-primary [&_svg]:size-4">
          <ArrowSquareOut /> Source
        </button>
      )}
    </div>
  )
}
