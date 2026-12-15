import { useState } from "react"
import { inBrowser, useCall } from "@/lib/api/call"
import { sampleApplied, type Applied } from "@/features/gpu/tools"
import { useCurve } from "@/features/gpu/use-curve"
import { Notice } from "@/ui/Notice"
import { Section } from "@/ui/Section"
import { useSectionScroll } from "../diagnose/sectionScroll"
import type { PlaceProps } from "../registry"
import { ClocksRows } from "./Clocks"
import { Cuda } from "./Cuda"
import { Curve } from "./Curve"
import { Driver } from "./Driver"
import { FanRows } from "./Fan"
import { GpuApplyBar } from "./GpuApplyBar"
import { AppliedRow, ApplyResult, PowerDial } from "./Power"
import { SensorRows } from "./Sensors"
import { cudaTarget } from "./sectionScroll"
import { Stress } from "./Stress"
import { Tune } from "./Tune"
import { useGpuApply } from "./useGpuApply"

/** GPU: power, clocks, fan and the voltage curve queue into one Apply bar; sensors, stress test and auto-tune read and test; the driver and CUDA and AI follow. The old CUDA tab id opens the last section. */
export default function Place({ live, section }: PlaceProps) {
  useSectionScroll(cudaTarget(section))
  const gpu = live.snap?.gpu
  const curve = useCurve()
  const now = useCall<Applied>("gpu_applied", {}, sampleApplied)
  const [curveKey, setCurveKey] = useState(0)
  const apply = useGpuApply(() => {
    curve.reload()
    now.reload()
    setCurveKey((k) => k + 1)
  })
  const { edits, setEdits } = apply

  return (
    <div className="flex flex-col gap-10 px-(--gutter) pt-2 pb-8">
      {!gpu && <Notice kind="empty" message="No NVIDIA GPU found." />}
      {gpu && (
        <>
          <Section title="Power">
            <PowerDial gpu={gpu} power={edits.power} onPower={(v) => setEdits((e) => ({ ...e, power: v }))} />
            <AppliedRow res={now.res} busy={apply.busy} onReset={() => void apply.reset()} />
            <ApplyResult result={apply.result} />
          </Section>
          <Section title="Clocks">
            <ClocksRows core={edits.core} mem={edits.mem} onCore={(v) => setEdits((e) => ({ ...e, core: v }))} onMem={(v) => setEdits((e) => ({ ...e, mem: v }))} />
          </Section>
          <Section title="Fan">
            <FanRows fans={gpu.fans} cardAuto={gpu.fanAuto ?? true} edit={edits.fan} onEdit={(f) => setEdits((e) => ({ ...e, fan: f }))} />
          </Section>
        </>
      )}
      <Section title="Curve">
        <Curve key={curveKey} curve={curve} canQueue={curve.source === "live" || inBrowser()} onEdit={(d) => setEdits((e) => ({ ...e, curve: d }))} />
      </Section>
      {gpu && (
        <>
          <Section title="Sensors">
            <SensorRows sensors={live.sensors} vramTotalGb={gpu.vramTotal / 1024 ** 3} limitW={gpu.limitMaxW || gpu.watts * 1.5} />
          </Section>
          <Section title="Stress test">
            <Stress />
          </Section>
          <Section title="Auto-tune">
            <Tune onKeep={(v) => setEdits((e) => ({ ...e, core: v }))} />
          </Section>
        </>
      )}
      <Driver />
      <Cuda gpu={gpu} />
      <GpuApplyBar
        edits={edits}
        busy={apply.busy}
        onApply={() => void apply.apply()}
        onDiscard={() => {
          apply.discard()
          setCurveKey((k) => k + 1)
        }}
      />
    </div>
  )
}
