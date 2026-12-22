// Heat (plan 2026-11-09-v0.3, goal 4): whether the CPU or GPU is slowing itself down, the cause
// in words, and the GPU tab when the fix lives there. Overheat alerts open this panel.
import { ArrowRight, Thermometer } from "@phosphor-icons/react"
import { Focusable } from "@/components/focusable"
import { Resolved, SampleMark } from "@/components/res-state"
import { Button } from "@/components/ui/button"
import { Panel } from "@/components/ui/panel"
import { StatusPill } from "@/components/ui/status-pill"
import { useCall } from "@/lib/api/call"
import { num } from "@/lib/format"
import { goTo } from "@/lib/nav"
import { heatReasons, sampleHeat, type Heat } from "./diag"

const CAUSE = { thermal: "It got too hot", power: "It hit its power limit", fan: "The fan curve is too gentle" }

export function HeatPanel() {
  const heat = useCall<Heat>("heat_status", {}, sampleHeat, 5000)
  return (
    <Focusable id="heat">
      <Panel title="Heat" description="Checked every 5 s." action={<SampleMark res={heat.res} />}>
        <Resolved res={heat.res} what="temperatures" compact>
          {(h) => (
            <div className="flex flex-col gap-4">
              <div className="grid grid-cols-2 gap-px overflow-hidden rounded-2xl border bg-border">
                <Chip name="CPU" temp={h.cpu.tempC} slowS={h.cpu.slowS} line={h.cpu.pctOfMax === undefined ? "Speed not readable" : `At ${Math.round(h.cpu.pctOfMax)}% of its top speed`} />
                <Chip name="GPU" temp={h.gpu.tempC} slowS={h.gpu.slowS} line={heatReasons(h.gpu.reasons) ?? "Nothing holding it back"} />
              </div>
              {h.cause && (
                <div className="flex flex-col gap-3 text-sm">
                  <p className="flex items-start gap-2">
                    <Thermometer className="mt-0.5 size-4 shrink-0 text-[var(--status-warn)]" />
                    <span>
                      <span className="font-medium">{CAUSE[h.cause]}.</span> <span className="text-muted-foreground">{h.advice}</span>
                    </span>
                  </p>
                  {h.gpu.slowS > 0 && (
                    <Button variant="outline" size="sm" className="self-start rounded-full" onClick={() => goTo("gpu")}>
                      Fan curve and power limit <ArrowRight />
                    </Button>
                  )}
                </div>
              )}
            </div>
          )}
        </Resolved>
      </Panel>
    </Focusable>
  )
}

function Chip({ name, temp, slowS, line }: { name: string; temp?: number; slowS: number; line: string }) {
  return (
    <div className="flex flex-col gap-1.5 bg-card p-4">
      <span className="flex items-center justify-between text-xs text-muted-foreground">
        {name}
        <StatusPill tone={slowS > 0 ? "warn" : "ok"} live={false}>{slowS > 0 ? `Slowed ${Math.round(slowS)} s` : "Full speed"}</StatusPill>
      </span>
      <span className="tabular text-2xl font-semibold tracking-tight">{num(temp ?? null, " °C")}</span>
      <span className="text-xs text-muted-foreground">{line}</span>
    </div>
  )
}
