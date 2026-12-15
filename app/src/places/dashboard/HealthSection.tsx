import { useState } from "react"
import { useCall } from "@/lib/api/call"
import { freedLabel } from "@/lib/live"
import { goTo } from "@/lib/nav"
import { cn } from "@/lib/utils"
import { Button } from "@/ui/Button"
import { Notice } from "@/ui/Notice"
import { Row } from "@/ui/Row"
import { Section } from "@/ui/Section"
import { KeptList, useKept } from "../apps/kept"
import { StatusLine } from "../apps/StatusLine"
import type { Live } from "../registry"
import { HEALTH_FIX_LABEL, HEALTH_WORD, sortHealth, type HealthFix, type HealthItem } from "./dashboard-rules"

const TONE = { good: "text-status-ok", warn: "text-status-warn", bad: "text-destructive" } as const

export const sampleHealth = (): { items: HealthItem[] } => ({
  items: [
    { id: "memory", level: "good", title: "Memory has room", detail: "8.8 GB ready to use." },
    { id: "standby", level: "warn", title: "Cache is holding 9.8 GB", detail: "Optimize hands it back now instead of waiting.", fix: { kind: "optimize" } },
    { id: "disk-c", level: "warn", title: "C: has 11 GB of junk", detail: "Temporary files and old update downloads.", fix: { kind: "clean" } },
    { id: "gpu-temp", level: "good", title: "GPU runs cool", detail: "61 °C under the current load." },
    { id: "startup", level: "bad", title: "4 apps start with Windows", detail: "Boot took 41 s last time.", fix: { kind: "tab", target: "taskmgr" } },
  ],
})

type RowsProps = { items: HealthItem[]; onFix: (item: HealthItem, f: HealthFix) => void }

/** One row per check, worst first: the status as a word (colour only repeats it), the reason, and at most one fix button. */
export function HealthRows({ items, onFix }: RowsProps) {
  return (
    <>
      {sortHealth(items).map((i) => (
        <Row
          key={i.id}
          title={i.title}
          sentence={i.detail}
          columns={[{ width: 112, children: <span className={cn("text-14 font-medium", TONE[i.level])}>{HEALTH_WORD[i.level]}</span> }]}
          control={<div className="flex w-28 justify-end">{i.fix && <Button onClick={() => onFix(i, i.fix!)}>{HEALTH_FIX_LABEL[i.fix.kind]}</Button>}</div>}
        />
      ))}
    </>
  )
}

/** What the PC is set to and whether it is well, as rows: a status word, the reason, and a one-click fix that runs Optimize or opens the place that fixes it. Re-read every 10 s. */
export function HealthSection({ live }: { live: Live }) {
  const health = useCall<{ items: HealthItem[] }>("health", {}, sampleHealth, 10_000)
  const kept = useKept(health.res)
  const [note, setNote] = useState<string | null>(null)

  async function fix(item: HealthItem, f: HealthFix) {
    if (f.kind === "optimize") {
      const r = await live.optimize()
      setNote(r.ok ? freedLabel(r.freedMb) : r.message)
      return health.reload()
    }
    if (f.kind === "tab") return goTo(f.target ?? "dashboard", item.id === "startup" ? "startup" : undefined)
    goTo(f.kind === "clean" ? "storage" : "tweaks")
  }

  return (
    <Section title="Health">
      <KeptList kept={kept} what="PC health" onRetry={health.reload}>
        {(h) =>
          h.items.length === 0 ? (
            <Notice kind="empty" message="Nothing to report yet." />
          ) : (
            <HealthRows items={h.items} onFix={fix} />
          )
        }
      </KeptList>
      {note && <StatusLine text={note} />}
    </Section>
  )
}
