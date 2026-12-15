// Heat: whether the CPU or GPU is slowing itself down, the cause in words, and the GPU place when the
// fix lives there. Overheat alerts open this section.
import { Focusable } from "@/components/focusable"
import { useCall } from "@/lib/api/call"
import { num } from "@/lib/format"
import { goTo } from "@/lib/nav"
import { cn } from "@/lib/utils"
import { heatReasons, sampleHeat, type Heat as HeatData } from "@/features/diagnose/diag"
import { Button } from "@/ui/Button"
import { Row } from "@/ui/Row"
import { Section } from "@/ui/Section"
import { Loaded } from "../safety/Loaded"

const CAUSE = { thermal: "It got too hot", power: "It hit its power limit", fan: "The fan curve is too gentle" }

function State({ slowS }: { slowS: number }) {
  return <span className={cn("text-14 font-medium", slowS > 0 ? "text-status-warn" : "text-status-ok")}>{slowS > 0 ? `Slowed ${Math.round(slowS)} s` : "Full speed"}</span>
}

const Temp = ({ v }: { v?: number }) => <span className="font-mono tabular text-16">{num(v ?? null, " °C")}</span>

export function HeatRows({ heat: h, onGpu }: { heat: HeatData; onGpu: () => void }) {
  return (
    <>
      <Row
        title="CPU"
        sentence={h.cpu.pctOfMax === undefined ? "Speed not readable" : `At ${Math.round(h.cpu.pctOfMax)}% of its top speed`}
        columns={[{ width: 90, children: <Temp v={h.cpu.tempC} /> }]}
        control={<State slowS={h.cpu.slowS} />}
      />
      <Row
        title="GPU"
        sentence={heatReasons(h.gpu.reasons) ?? "Nothing holding it back"}
        columns={[{ width: 90, children: <Temp v={h.gpu.tempC} /> }]}
        control={<State slowS={h.gpu.slowS} />}
      />
      {h.cause && <Row title={CAUSE[h.cause]} sentence={h.advice} control={h.gpu.slowS > 0 ? <Button onClick={onGpu}>Fan curve and power limit</Button> : undefined} />}
    </>
  )
}

export function Heat() {
  const heat = useCall<HeatData>("heat_status", {}, sampleHeat, 5000)
  return (
    <Focusable id="heat" className="rounded-lg">
      <Section title="Heat">
        <Loaded res={heat.res} what="your temperatures" reload={heat.reload} rows={2}>
          {(h) => <HeatRows heat={h} onGpu={() => goTo("gpu")} />}
        </Loaded>
      </Section>
    </Focusable>
  )
}
