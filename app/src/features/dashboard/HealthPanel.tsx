// Health at a glance (plan Q80): what is fine, what to look at, and a one-click fix that runs
// Optimize or opens the tab that fixes it. Re-read every 10 s.
import { useState } from "react"
import { CheckCircle, Warning, XCircle } from "@phosphor-icons/react"
import { Resolved, SampleMark } from "@/components/res-state"
import { Button } from "@/components/ui/button"
import { Panel } from "@/components/ui/panel"
import { freedLabel } from "@/lib/live"
import { useCall } from "@/lib/api/call"
import { goTo } from "@/lib/nav"
import type { useLive } from "@/lib/use-live"
import { cn } from "@/lib/utils"

type Level = "good" | "warn" | "bad"
type Fix = { kind: "optimize" | "tab" | "tweaks" | "clean"; target?: string }
export type HealthItem = { id: string; level: Level; title: string; detail: string; fix?: Fix }

const sampleHealth = (): { items: HealthItem[] } => ({
  items: [
    { id: "memory", level: "good", title: "Memory has room", detail: "8.8 GB ready to use." },
    { id: "standby", level: "warn", title: "Cache is holding 9.8 GB", detail: "Optimize hands it back now instead of waiting.", fix: { kind: "optimize" } },
    { id: "disk-c", level: "warn", title: "C: has 11 GB of junk", detail: "Temporary files and old update downloads.", fix: { kind: "clean" } },
    { id: "gpu-temp", level: "good", title: "GPU runs cool", detail: "61 °C under the current load." },
    { id: "startup", level: "bad", title: "4 apps start with Windows", detail: "Boot took 41 s last time.", fix: { kind: "tab", target: "taskmgr" } },
  ],
})

const ICON = { good: CheckCircle, warn: Warning, bad: XCircle }
const TONE = { good: "text-[var(--status-ok)]", warn: "text-[var(--status-warn)]", bad: "text-destructive" }
const ORDER = { bad: 0, warn: 1, good: 2 }
const FIX_LABEL = { optimize: "Optimize", tab: "Open", tweaks: "See tweaks", clean: "Clean up" }

export function HealthPanel({ live }: { live: ReturnType<typeof useLive> }) {
  const health = useCall<{ items: HealthItem[] }>("health", {}, sampleHealth, 10_000)
  const [note, setNote] = useState<string | null>(null)

  async function fix(f: Fix) {
    if (f.kind === "optimize") {
      const r = await live.optimize()
      setNote(r.ok ? freedLabel(r.freedMb) : r.message)
      return health.reload()
    }
    goTo(f.kind === "tab" ? (f.target ?? "dashboard") : f.kind === "clean" ? "storage" : "tweaks")
  }

  const items = health.res?.kind === "live" || health.res?.kind === "sample" ? health.res.data.items : []
  const todo = items.filter((i) => i.level !== "good").length
  return (
    <Panel
      title={items.length ? (todo ? `${todo} thing${todo === 1 ? "" : "s"} to look at` : "Everything looks healthy") : "Health"}
      action={<SampleMark res={health.res} />}
      flush
    >
      <Resolved res={health.res} what="PC health" compact>
        {(h) => (
          <ul className="divide-y">
            {[...h.items].sort((a, b) => ORDER[a.level] - ORDER[b.level]).map((i) => {
              const Icon = ICON[i.level]
              return (
                <li key={i.id} className="flex items-center gap-3 px-5 py-3">
                  <Icon className={cn("size-5 shrink-0", TONE[i.level])} aria-label={i.level} />
                  <span className="min-w-0 flex-1">
                    <span className="block text-sm font-medium">{i.title}</span>
                    <span className="block truncate text-xs text-muted-foreground">{i.detail}</span>
                  </span>
                  {i.fix && (
                    <Button size="sm" variant={i.fix.kind === "optimize" ? "default" : "outline"} className="rounded-full" onClick={() => fix(i.fix!)}>
                      {FIX_LABEL[i.fix.kind]}
                    </Button>
                  )}
                </li>
              )
            })}
          </ul>
        )}
      </Resolved>
      {note && <p className="border-t px-5 py-3 text-sm text-muted-foreground" role="status">{note}</p>}
    </Panel>
  )
}
