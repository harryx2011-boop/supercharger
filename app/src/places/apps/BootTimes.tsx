import type { Boot } from "@/features/taskmgr/procs"
import { cn } from "@/lib/utils"

/** The last boot in seconds as one figure, and the last five starts as narrow bars on the ground; the latest is the yellow one. */
export function BootTimes({ boots }: { boots: Boot[] }) {
  if (!boots.length) return <p className="px-3 py-6 text-14 text-muted-foreground">No boots recorded yet.</p>
  const max = Math.max(...boots.map((b) => b.ms))
  const last = boots[boots.length - 1]
  return (
    <div className="flex flex-wrap items-end gap-x-14 gap-y-4 px-3 py-6">
      <p className="text-44 leading-none font-semibold tabular-nums">
        {(last.ms / 1000).toFixed(0)} s <span className="text-16 font-normal text-muted-foreground">last boot</span>
      </p>
      <div role="img" aria-label={`Boot times: ${boots.map((b) => `${(b.ms / 1000).toFixed(0)} s`).join(", ")}`} className="flex h-16 items-end gap-3">
        {boots.map((b, i) => (
          <div key={b.t} className="flex h-full w-9 flex-col items-stretch justify-end gap-1" title={`${new Date(b.t * 1000).toLocaleDateString()}, ${(b.ms / 1000).toFixed(1)} s`}>
            <div className={cn("rounded-t-sm", i === boots.length - 1 ? "bg-primary" : "bg-line-hi")} style={{ height: `${(b.ms / max) * 100}%` }} />
            <span className="text-center font-mono text-12 tabular-nums text-muted-foreground">{(b.ms / 1000).toFixed(0)}</span>
          </div>
        ))}
      </div>
    </div>
  )
}
