// What the card runs now (plan Q92): every difference from stock in one line, with Reset to
// stock beside it; quiet "Stock settings" when nothing is changed.
import { Lightning } from "@phosphor-icons/react"
import { SampleMark } from "@/components/res-state"
import type { Res } from "@/lib/api/call"
import { cn } from "@/lib/utils"
import { ApplyBar } from "./ApplyBar"
import { appliedSummary, type Applied } from "./tools"

export function AppliedBanner({ res, onApplied }: { res: Res<Applied> | null; onApplied: () => void }) {
  if (!res || res.kind === "error") return null
  const s = res.kind === "unbuilt" ? null : appliedSummary(res.data)
  return (
    <div className={cn("flex flex-wrap items-center gap-3 rounded-2xl border px-5 py-3", s && !s.stock && "border-primary/40 bg-primary/5")}>
      <Lightning className={cn("size-5", s && !s.stock ? "text-primary" : "text-muted-foreground")} />
      <span className="text-sm">
        {!s ? (
          <span className="text-muted-foreground">Reading what is applied to the card arrives with the next update.</span>
        ) : s.stock ? (
          <span className="text-muted-foreground">Stock settings: nothing changed on the card.</span>
        ) : (
          <>
            <span className="font-medium">Applied: </span>
            {s.parts.join(" · ")}
          </>
        )}
      </span>
      <SampleMark res={res} />
      <ApplyBar className="ml-auto flex-row-reverse" variant="outline" label="Reset to stock" onApplied={onApplied} action={() => ({ kind: "reset" })} />
    </div>
  )
}
