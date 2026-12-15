// CUDA calls (Contract "cuda_*") with browser-only sample data, always marked as sample.
import { call } from "@/lib/api/call"

export type CudaInfo = {
  gpuName: string
  driver: string
  cudaVersion: string
  computeCapability: string
  torch: { found: boolean; version?: string; cuda?: string; message?: string }
  ollama: { running: boolean; models: { name: string; sizeBytes: number; vramBytes: number }[] }
}
export type VramApp = { pid: number; name: string; dedicatedBytes: number; sharedBytes: number }
export type Preset = { id: string; name: string; env: { key: string; value: string }[]; on: boolean }

const GB = 1024 ** 3
let tick = 0

export const sampleInfo = (): CudaInfo => ({
  gpuName: "Sample GPU",
  driver: "Sample driver",
  cudaVersion: "Sample",
  computeCapability: "—",
  torch: { found: false, message: "Sample: PyTorch not probed." },
  ollama: { running: true, models: [{ name: "llama3.1:8b", sizeBytes: 4.9 * GB, vramBytes: 5.6 * GB }, { name: "qwen2.5-coder:7b", sizeBytes: 4.7 * GB, vramBytes: 0 }] },
})

/** Sample only: Ollama's shared memory creeps up so the spill alert can be seen in the preview. */
export function sampleVramApps(): VramApp[] {
  tick++
  return [
    { pid: 4120, name: "ollama_llama_server.exe", dedicatedBytes: 5.6 * GB, sharedBytes: Math.min(2.4, 0.1 * tick) * GB },
    { pid: 3388, name: "RobloxPlayerBeta.exe", dedicatedBytes: 1.6 * GB, sharedBytes: 0.1 * GB },
    { pid: 2210, name: "dwm.exe", dedicatedBytes: 0.4 * GB, sharedBytes: 0.05 * GB },
  ]
}

let presetsOn = new Set<string>()
export const samplePresets = (): Preset[] => [
  { id: "alloc-conf", name: "Fewer out-of-memory errors", env: [{ key: "PYTORCH_CUDA_ALLOC_CONF", value: "expandable_segments:True,garbage_collection_threshold:0.8" }], on: presetsOn.has("alloc-conf") },
  { id: "lazy-load", name: "Faster CUDA start", env: [{ key: "CUDA_MODULE_LOADING", value: "LAZY" }], on: presetsOn.has("lazy-load") },
  { id: "ollama-flash", name: "Ollama flash attention", env: [{ key: "OLLAMA_FLASH_ATTENTION", value: "1" }], on: presetsOn.has("ollama-flash") },
  { id: "ollama-kv-q8", name: "Ollama 8-bit KV cache (less VRAM)", env: [{ key: "OLLAMA_KV_CACHE_TYPE", value: "q8_0" }], on: presetsOn.has("ollama-kv-q8") },
]

export const presetSet = (id: string, on: boolean) =>
  call<{ ok: boolean; message?: string }>("cuda_preset_set", { id, on }, () => {
    presetsOn = new Set(on ? [...presetsOn, id] : [...presetsOn].filter((x) => x !== id))
    return { ok: true, message: "Sample: nothing changed on your PC." }
  })
