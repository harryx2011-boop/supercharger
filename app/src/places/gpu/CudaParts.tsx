// The rows of the CUDA and AI section: versions, video memory by app, presets, Ollama models.
import type { ReactNode } from "react"
import { bytes } from "@/lib/format"
import type { CudaInfo, Preset, VramApp } from "@/features/cuda/api"
import { Button } from "@/ui/Button"
import { Notice } from "@/ui/Notice"
import { Row } from "@/ui/Row"
import { Switch } from "@/ui/Switch"

/** A subheading inside the CUDA and AI section with its ruled rows under it. */
export function Sub({ title, children }: { title: string; children: ReactNode }) {
  return (
    <div className="mt-10">
      <h3 className="mb-2 text-16 font-semibold">{title}</h3>
      <div className="border-t border-border">{children}</div>
    </div>
  )
}

function Fact({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="flex min-h-11 items-center justify-between gap-4 border-b border-border px-3 py-2.5 text-14">
      <span className="text-muted-foreground">{label}</span>
      <span className="min-w-0 truncate text-right">{children}</span>
    </div>
  )
}

const mono = "font-mono tabular"

export function VersionRows({ info: i, probe, onProbe }: { info: CudaInfo; probe: boolean; onProbe: () => void }) {
  return (
    <>
      <Fact label="GPU">{i.gpuName}</Fact>
      <Fact label="Driver">
        <span className={mono}>{i.driver}</span>
      </Fact>
      <Fact label="CUDA">
        <span className={mono}>{i.cudaVersion}</span>
      </Fact>
      <Fact label="Compute capability">
        <span className={mono}>{i.computeCapability}</span>
      </Fact>
      <Fact label="PyTorch">
        {i.torch.found ? (
          <span className={mono}>
            {i.torch.version}, CUDA {i.torch.cuda ?? "none"}
          </span>
        ) : probe ? (
          <span className="text-muted-foreground">{i.torch.message ?? "Not found"}</span>
        ) : (
          <Button onClick={onProbe}>Check PyTorch</Button>
        )}
      </Fact>
    </>
  )
}

export function VramRows({ list }: { list: VramApp[] }) {
  const cols = "grid grid-cols-[minmax(0,1fr)_6rem_6rem] items-center gap-4 border-b border-border px-3 text-14"
  return (
    <>
      <div className={`${cols} min-h-9 text-muted-foreground`}>
        <span>App</span>
        <span className="text-right">Dedicated</span>
        <span className="text-right">Shared</span>
      </div>
      {[...list]
        .sort((a, b) => b.dedicatedBytes - a.dedicatedBytes)
        .map((a) => (
          <div key={a.pid} className={`${cols} min-h-11`}>
            <span className="truncate">{a.name}</span>
            <span className={`${mono} text-right`}>{bytes(a.dedicatedBytes)}</span>
            <span className={`${mono} text-right text-muted-foreground`}>{bytes(a.sharedBytes)}</span>
          </div>
        ))}
    </>
  )
}

export function PresetRows({ list, onToggle }: { list: Preset[]; onToggle: (p: Preset, on: boolean) => void }) {
  return (
    <>
      {list.map((p) => (
        <Row
          key={p.id}
          title={p.name}
          sentence={<span className="block truncate font-mono text-12">{p.env.map((e) => `${e.key}=${e.value}`).join(" ")}</span>}
          control={
            <>
              <span className="w-7 text-right text-14">{p.on ? "On" : "Off"}</span>
              <Switch checked={p.on} onCheckedChange={(v) => onToggle(p, v)} label={p.name} />
            </>
          }
        />
      ))}
    </>
  )
}

export function OllamaRows({ info: i }: { info: CudaInfo }) {
  return (
    <>
      <Fact label="Status">{i.ollama.running ? "Running" : "Not running"}</Fact>
      {i.ollama.models.length === 0 ? (
        <Notice kind="empty" message="No models found." />
      ) : (
        i.ollama.models.map((m) => (
          <Row
            key={m.name}
            title={<span className="block truncate font-mono text-14">{m.name}</span>}
            sentence={m.vramBytes ? `Loaded, ${bytes(m.vramBytes)} of video memory` : "Not loaded"}
            columns={[{ width: 80, children: <span className={`${mono} text-14`}>{bytes(m.sizeBytes)}</span> }]}
          />
        ))
      )}
    </>
  )
}
