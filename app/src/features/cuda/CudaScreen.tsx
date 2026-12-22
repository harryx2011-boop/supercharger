// CUDA tab (plan Q72, Q91): driver and CUDA versions, which app holds how much video memory,
// a spill alert when an AI app overflows into shared memory, PyTorch/Ollama presets as user
// environment variables, the Ollama models, and the quick AI benchmark.
import { useEffect, useRef, useState } from "react"
import { Warning } from "@phosphor-icons/react"
import { Resolved, SampleMark } from "@/components/res-state"
import { Button } from "@/components/ui/button"
import { ListRow } from "@/components/ui/list-row"
import { Panel } from "@/components/ui/panel"
import { Progress } from "@/components/ui/progress"
import { Switch } from "@/components/ui/switch"
import { useCall } from "@/lib/api/call"
import { bytes } from "@/lib/format"
import type { useLive } from "@/lib/use-live"
import { AiBench } from "./AiBench"
import { presetSet, sampleInfo, samplePresets, sampleVramApps, type CudaInfo, type Preset, type VramApp } from "./api"
import { spillAlert, type VramSample } from "./spill"

const WINDOW = 10

export function CudaScreen({ live }: { live: ReturnType<typeof useLive> }) {
  const gpu = live.snap?.gpu
  const [probe, setProbe] = useState(false)
  const info = useCall<CudaInfo>("cuda_info", { probeTorch: probe }, sampleInfo)
  const apps = useCall<VramApp[]>("cuda_vram_apps", {}, sampleVramApps, 2000)
  const presets = useCall<Preset[]>("cuda_presets", {}, samplePresets)
  const [note, setNote] = useState<string | null>(null)

  // Spill history: dedicated + shared over the last ~20 s, kept while the tab is open.
  const samples = useRef<VramSample[]>([])
  const [spill, setSpill] = useState(false)
  const total = gpu?.vramTotal ?? 0
  const used = gpu?.vramUsed ?? 0
  useEffect(() => {
    if (apps.res?.kind !== "live" && apps.res?.kind !== "sample") return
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
    <div className="flex flex-col gap-6">
      {spill && (
        <div role="alert" className="flex items-start gap-3 rounded-2xl border border-[var(--status-warn)]/50 bg-[var(--status-warn)]/10 px-5 py-4 text-sm">
          <Warning className="mt-0.5 size-5 shrink-0 text-[var(--status-warn)]" />
          <span>
            <span className="font-medium">Video memory is spilling into system memory.</span> An AI app ran out of VRAM and is now much slower. Close another GPU app, use a smaller model, or turn on the 8-bit KV cache preset below.
          </span>
        </div>
      )}

      <Resolved res={info.res} what="CUDA details">
        {(i) => (
          <section aria-label="Versions" className="grid grid-cols-2 gap-px overflow-hidden rounded-3xl border bg-border md:grid-cols-5">
            <Cell label="GPU" value={i.gpuName} />
            <Cell label="Driver" value={i.driver} />
            <Cell label="CUDA" value={i.cudaVersion} />
            <Cell label="Compute capability" value={i.computeCapability} />
            <div className="flex flex-col gap-1.5 bg-card px-5 py-4">
              <span className="flex items-center justify-between text-xs text-muted-foreground">PyTorch <SampleMark res={info.res} /></span>
              {i.torch.found ? (
                <span className="tabular text-lg font-semibold">{i.torch.version} · CUDA {i.torch.cuda ?? "none"}</span>
              ) : probe ? (
                <span className="text-sm text-muted-foreground">{i.torch.message ?? "Not found"}</span>
              ) : (
                <Button variant="outline" size="sm" className="self-start rounded-full" onClick={() => setProbe(true)}>Check PyTorch</Button>
              )}
            </div>
          </section>
        )}
      </Resolved>

      <div className="grid items-start gap-4 lg:grid-cols-2">
        <Panel
          title="Video memory by app"
          action={<span className="flex items-center gap-2"><SampleMark res={apps.res} />{gpu && <span className="tabular text-sm">{bytes(used)} of {bytes(total)}</span>}</span>}
        >
          {gpu && <Progress value={(used / total) * 100} className="mb-4 h-3 *:data-[slot=progress-indicator]:bg-foreground/85" />}
          <Resolved res={apps.res} what="video memory by app" compact>
            {(list) => (
              <div className="flex flex-col gap-2 text-sm">
                <div className="grid grid-cols-[1fr_5.5rem_5.5rem] gap-3 text-xs text-muted-foreground">
                  <span>App</span><span className="text-right">Dedicated</span><span className="text-right">Shared</span>
                </div>
                {[...list].sort((a, b) => b.dedicatedBytes - a.dedicatedBytes).map((a) => (
                  <div key={a.pid} className="grid grid-cols-[1fr_5.5rem_5.5rem] gap-3">
                    <span className="truncate">{a.name}</span>
                    <span className="tabular text-right">{bytes(a.dedicatedBytes)}</span>
                    <span className="tabular text-right text-muted-foreground">{bytes(a.sharedBytes)}</span>
                  </div>
                ))}
              </div>
            )}
          </Resolved>
        </Panel>
        <AiBench />
      </div>

      <div className="grid items-start gap-4 lg:grid-cols-2">
        <Panel title="AI presets" description="Settings for AI apps you start from now on. Undo removes them." action={<SampleMark res={presets.res} />} flush>
          <Resolved res={presets.res} what="AI presets" compact>
            {(list) => (
              <div className="divide-y">
                {list.map((p) => (
                  <ListRow
                    key={p.id}
                    title={p.name}
                    description={p.env.map((e) => `${e.key}=${e.value}`).join(" ")}
                    actions={<Switch checked={p.on} onCheckedChange={(v) => toggle(p, v)} aria-label={p.name} />}
                  />
                ))}
              </div>
            )}
          </Resolved>
          {note && <p className="border-t px-5 py-3 text-sm text-muted-foreground" role="status">{note}</p>}
        </Panel>
        <Panel title="Ollama models" flush>
          <Resolved res={info.res} what="Ollama models" compact>
            {(i) => (
              <>
                <p className="border-b px-5 py-2 text-xs text-muted-foreground">{i.ollama.running ? "Ollama is running" : "Ollama is not running"}</p>
                {i.ollama.models.length === 0 ? (
                  <p className="px-5 py-6 text-sm text-muted-foreground">No models found.</p>
                ) : (
                  <div className="divide-y">
                    {i.ollama.models.map((m) => (
                      <ListRow key={m.name} title={m.name} description={m.vramBytes ? `Loaded · ${bytes(m.vramBytes)} of video memory` : "Not loaded"} meta={bytes(m.sizeBytes)} />
                    ))}
                  </div>
                )}
              </>
            )}
          </Resolved>
        </Panel>
      </div>
    </div>
  )
}

function Cell({ label, value }: { label: string; value: string }) {
  return (
    <div className="flex flex-col gap-1.5 bg-card px-5 py-4">
      <span className="text-xs text-muted-foreground">{label}</span>
      <span className="tabular truncate text-lg font-semibold" title={value}>{value}</span>
    </div>
  )
}
