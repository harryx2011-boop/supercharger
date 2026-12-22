// One tweak in the Faceplate library (v0.5 B5): area category, name, one line, the change it
// makes (`MenuShowDelay 400 → 200`), its state as an LED, and the toggle. Costs live in the
// steps panel, not on the card (no generic chips, ui-anti-vibe).
import { ArrowsClockwise } from "@phosphor-icons/react"
import { Switch } from "@/components/ui/switch"
import { cn } from "@/lib/utils"
import { changeLine } from "./change"
import type { Tweak } from "./queue"

const STATE: Record<Tweak["state"], string> = { on: "On", off: "Off", partial: "Partly on", unknown: "State unknown" }

type Props = {
  t: Tweak
  queued: boolean | undefined
  odSet: boolean
  selected: boolean
  onToggle: (on: boolean) => void
  onSteps: () => void
}

export function TweakCard({ t, queued, odSet, selected, onToggle, onSteps }: Props) {
  const checked = queued ?? t.state === "on"
  const line = changeLine(t)
  const status = queued === undefined ? STATE[t.state] : queued ? "Will turn on" : "Will turn off"
  return (
    <article
      className={cn(
        "flex min-w-0 flex-col gap-3 border-r border-b border-rack bg-card p-5 transition-colors duration-(--dur-fast)",
        queued !== undefined && "bg-primary/5",
        selected && "bg-secondary",
      )}
    >
      <header className="flex items-start gap-3">
        <div className="min-w-0 flex-1">
          <p className="module-label">
            {t.category}
            {t.expert && <span className="text-destructive"> · Expert</span>}
          </p>
          <h3 className="mt-1.5 text-base leading-snug font-semibold text-balance">{t.name}</h3>
        </div>
        <Switch checked={checked} onCheckedChange={onToggle} aria-label={`${t.name}: ${checked ? "on" : "off"}`} />
      </header>
      <p className="line-clamp-2 text-sm text-muted-foreground">{t.what}</p>
      {line && (
        <p className="flex min-w-0 flex-wrap items-baseline gap-x-2 font-mono text-[13px]">
          <span className="truncate text-muted-foreground">{line.name}</span>
          <span className="tabular break-all text-muted-foreground">{line.from}</span>
          <span className="text-muted-foreground" aria-label="becomes">→</span>
          <span className="tabular break-all text-primary">{line.to}</span>
          {line.more > 0 && <span className="text-muted-foreground">+{line.more} more</span>}
        </p>
      )}
      <footer className="mt-auto flex flex-wrap items-center gap-x-3 gap-y-1 pt-1 text-sm">
        <span className="flex items-center gap-2">
          <span
            aria-hidden
            className={cn(
              "size-(--led-md) rounded-full transition-colors duration-(--dur-fast)",
              queued !== undefined ? "bg-primary" : t.state === "on" ? "bg-led-on" : t.state === "partial" ? "bg-led-dim" : "bg-led-off",
            )}
          />
          <span className={cn(queued !== undefined ? "text-foreground" : "text-muted-foreground")}>{status}</span>
        </span>
        {odSet && (
          <span className="flex items-center gap-1.5 text-muted-foreground [&_svg]:size-4">
            <ArrowsClockwise /> Set by optimizerDuck
          </span>
        )}
        {t.evidence === "unproven" && <span className="text-muted-foreground">Unproven</span>}
        <button
          type="button"
          onClick={onSteps}
          aria-pressed={selected}
          className="press ml-auto min-h-9 rounded-full px-1 font-semibold text-primary"
        >
          Steps
        </button>
      </footer>
    </article>
  )
}
