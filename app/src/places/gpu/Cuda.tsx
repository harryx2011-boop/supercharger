// CUDA and AI, the last section: driver and CUDA versions, which app holds how much video memory, a
// spill alert when an AI app overflows into shared memory, PyTorch and Ollama presets as user
// environment variables, the Ollama models, and the quick AI benchmark.
import { useEffect, useRef, useState } from "react"
import { hasData, useCall } from "@/lib/api/call"
import { bytes } from "@/lib/format"
import type { Gpu } from "@/lib/live"
import { presetSet, sampleInfo, samplePresets, sampleVramApps, type CudaInfo, type Preset, type VramApp } from "@/features/cuda/api"
import { spillAlert, type VramSample } from "@/features/cuda/spill"
import { Notice } from "@/ui/Notice"
import { Section } from "@/ui/Section"
import { Loaded } from "../safety/Loaded"
import { Bench } from "./Bench"
import { OllamaRows, PresetRows, Sub, VersionRows, VramRows } from "./CudaParts"

const WINDOW = 10

export function Cuda({ gpu }: { gpu: Gpu | null | undefined }) {
  const [probe, setProbe] = useState(false)
  const info = useCall<CudaInfo>("cuda_info", { probeTorch: probe }, sampleInfo)
  const apps = useCall<VramApp[]>("cuda_vram_apps", {}, sampleVramApps, 2000)
  const presets = useCall<Preset[]>("cuda_presets", {}, samplePresets)
  const [note, setNote] = useState<string | null>(null)

  // Spill history: dedicated and shared over the last ~20 s, kept while the place is open.
  const samples = useRef<VramSample[]>([])
  const [spill, setSpill] = useState(false)
  const total = gpu?.vramTotal ?? 0
  const used = gpu?.vramUsed ?? 0
  useEffect(() => {
    if (!hasData(apps.res)) return
    const sum = apps.res.data.reduce((a, x) => ({ dedicated: a.dedicated + x.dedicatedBytes, shared: a.shared + x.sharedBytes }), { dedicated: 0, shared: 0 })
    // The card's own reading of dedicated use beats the per-app sum when it is higher.
    sum.dedicated = Math.max(sum.dedicated, used)
    samples.current = [...samples.current.slice(-(WINDOW - 1)), sum]
    setSpill(spillAlert(samples.current, total))
  }, [apps.res]) // eslint-disable-line react-hooks/exhaustive-deps

  async function toggle(p: Preset, on: boolean) {
    const r = await presetSet(p.id, on)
    setNote(r.kind === "unbuilt" ? "Presets are not available yet." : r.kind === "error" ? r.message : (r.data.message ?? (on ? `${p.name} is on for apps you start from now on.` : `${p.name} is off.`)))
    presets.reload()
  }

  return (
    <div id="cuda" className="scroll-mt-4">
      <Section title="CUDA and AI">
        {spill && (
          <Notice
            kind="error"
            message="Video memory is spilling into system memory. An AI app ran out of VRAM and is now much slower. Close another GPU app, use a smaller model, or turn on the 8-bit KV cache preset below."
          />
        )}
        <Loaded res={info.res} what="the CUDA details" reload={info.reload} rows={5}>
          {(i) => <VersionRows info={i} probe={probe} onProbe={() => setProbe(true)} />}
        </Loaded>

        <Sub title="Video memory by app">
          {gpu && (
            <div className="flex flex-col gap-2 border-b border-border px-3 py-3">
              <span className="font-mono tabular text-14">
                {bytes(used)} of {bytes(total)}
              </span>
              <div role="progressbar" aria-label="Video memory in use" aria-valuenow={Math.round((used / total) * 100)} aria-valuemin={0} aria-valuemax={100} className="h-1 bg-line-ctl">
                <div className="h-full bg-foreground" style={{ width: `${Math.min(100, (used / total) * 100)}%` }} />
              </div>
            </div>
          )}
          <Loaded res={apps.res} what="video memory by app" reload={apps.reload} rows={3}>
            {(list) => <VramRows list={list} />}
          </Loaded>
        </Sub>

        <Sub title="AI presets">
          <Loaded res={presets.res} what="the AI presets" reload={presets.reload} rows={4}>
            {(list) => <PresetRows list={list} onToggle={(p, on) => void toggle(p, on)} />}
          </Loaded>
          {note && <Notice kind="empty" message={note} />}
          <p className="mt-3 text-14 text-muted-foreground">Settings for AI apps you start from now on. Undo removes them.</p>
        </Sub>

        <Sub title="Ollama models">
          <Loaded res={info.res} what="the Ollama models" reload={info.reload} rows={3}>
            {(i) => <OllamaRows info={i} />}
          </Loaded>
        </Sub>

        <Sub title="Quick AI benchmark">
          <Bench />
        </Sub>
      </Section>
    </div>
  )
}
