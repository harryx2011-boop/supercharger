// GPU tab: power-limit dial, clock offsets, fan curve and the V/F curve editor.
// Reads are live; every Apply goes through `apply_gpu` behind a UAC prompt (spec F9).
// Lively round (plan Q92): applied-state banner, live sensor graphs, stress test, auto-tune.
import { useState } from "react"
import { Panel } from "@/components/ui/panel"
import { Slider } from "@/components/ui/slider"
import { StatusPill } from "@/components/ui/status-pill"
import { Dial } from "@/components/dial/dial"
import { useCall } from "@/lib/api/call"
import type { useLive } from "@/lib/use-live"
import { AppliedBanner } from "./AppliedBanner"
import { SensorGraphs } from "./SensorGraphs"
import { AutotunePanel, StressPanel } from "./StressPanel"
import { sampleApplied, type Applied } from "./tools"
import { gpuAction } from "./apply"
import { ApplyBar } from "./ApplyBar"
import { CurveEditor } from "./CurveEditor"
import { FanCurve } from "./FanCurve"
import { useCurve } from "./use-curve"

export function GpuScreen({ live }: { live: ReturnType<typeof useLive> }) {
  const gpu = live.snap?.gpu
  const curve = useCurve()
  const now = useCall<Applied>("gpu_applied", {}, sampleApplied)
  // null = untouched: Apply sends only what the user changed (the card's offsets are not read back).
  const [picked, setPicked] = useState<number | null>(null)
  const [core, setCore] = useState<number | null>(null)
  const [mem, setMem] = useState<number | null>(null)
  // Range and stock limit come from the card (NVML); 0 means the driver did not report them.
  const hasLimits = !!gpu && gpu.limitMaxW > gpu.limitMinW
  const limit = picked ?? gpu?.limitW ?? gpu?.limitDefaultW ?? 0
  const edits = gpuAction({ powerLimitW: hasLimits ? picked : null, coreOffsetMhz: core, memOffsetMhz: mem })
  // After any confirmed write: clear edits (the dial follows the card again) and re-read the curve.
  const applied = () => {
    setPicked(null)
    setCore(null)
    setMem(null)
    curve.reload()
    now.reload()
  }

  return (
    <div className="flex flex-col gap-6">
      <div className="flex flex-wrap items-center gap-3">
        <p className="text-lg font-medium">{gpu?.name ?? "No NVIDIA GPU found"}</p>
        {gpu && <StatusPill tone="ok" live={false}>{Math.round(gpu.tempC)} °C · {Math.round(gpu.watts)} W now</StatusPill>}
      </div>
      {gpu && <AppliedBanner res={now.res} onApplied={applied} />}
      {gpu && <SensorGraphs sensors={live.sensors} vramTotalGb={gpu.vramTotal / 1024 ** 3} limitW={gpu.limitMaxW || gpu.watts * 1.5} />}

      <div className="grid gap-6 xl:grid-cols-[auto_1fr]">
        <section className="flex flex-col items-center gap-2 rounded-3xl border bg-card px-8 py-6">
          {hasLimits ? (
            <>
              <Dial value={limit} onValueChange={setPicked} min={gpu.limitMinW} max={gpu.limitMaxW} step={5} size={240} label="Power limit" valueText={`${limit} watts`}>
                <div className="flex flex-col items-center">
                  <span className="tabular text-4xl font-semibold tracking-tight">{limit} W</span>
                  <span className="text-sm text-muted-foreground">Power limit</span>
                </div>
              </Dial>
              <p className="text-xs text-muted-foreground">
                Stock {gpu.limitDefaultW} W · range {gpu.limitMinW}–{gpu.limitMaxW} W
              </p>
            </>
          ) : (
            <p className="max-w-56 py-20 text-center text-sm text-muted-foreground">This GPU does not report a power limit range.</p>
          )}
        </section>

        <div className="grid items-start gap-4 md:grid-cols-2">
          <Panel title="Power and clocks" description="The power limit from the dial, plus clock offsets.">
            <div className="flex flex-col gap-5">
              {/* Ranges sit on the 15 MHz grid through 0: core +-990, memory -1995..6000. */}
              <Offset label="Core" value={core} min={-990} max={990} onChange={setCore} />
              <Offset label="Memory" value={mem} min={-1995} max={6000} onChange={setMem} />
              {gpu && <ApplyBar label="Apply power and clocks" disabled={!edits} onApplied={applied} action={() => edits!} />}
            </div>
          </Panel>
          <Panel title="Fan curve" description="Fan speed rises with GPU temperature.">
            {gpu ? <FanCurve fans={gpu.fans} auto={gpu.fanAuto ?? true} onApplied={applied} /> : <p className="text-sm text-muted-foreground">No NVIDIA GPU found.</p>}
          </Panel>
        </div>
      </div>

      <CurveEditor curve={curve} onApplied={applied} />

      {gpu && (
        <div className="grid items-start gap-4 lg:grid-cols-2">
          <StressPanel />
          <AutotunePanel onApplied={applied} />
        </div>
      )}
    </div>
  )
}

function Offset({ label, value, min, max, onChange }: { label: string; value: number | null; min: number; max: number; onChange: (v: number) => void }) {
  return (
    <div className="flex flex-col gap-2">
      <div className="flex justify-between text-sm">
        <span className="text-muted-foreground">{label}</span>
        <span className="tabular font-medium">{value === null ? "Unchanged" : `${value > 0 ? `+${value}` : value} MHz`}</span>
      </div>
      <Slider value={[value ?? 0]} min={min} max={max} step={15} onValueChange={([v]) => onChange(v)} aria-label={`${label} clock offset`} />
    </div>
  )
}
