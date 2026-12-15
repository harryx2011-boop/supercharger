// Quick AI benchmark (plan Q91): a 512 x 512 float matrix multiply on the GPU through WebGPU in
// the window itself, timed over a few rounds, reported as GFLOPS. Not a substitute for a real
// model run; it shows whether the GPU path is healthy and how a change moved it.
// ponytail: loose WebGPU types (no @webgpu/types dependency); add the package if this grows.
/* eslint-disable @typescript-eslint/no-explicit-any */

const N = 512
const ROUNDS = 20

const SHADER = `
@group(0) @binding(0) var<storage, read> a: array<f32>;
@group(0) @binding(1) var<storage, read> b: array<f32>;
@group(0) @binding(2) var<storage, read_write> c: array<f32>;
@compute @workgroup_size(16, 16)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
  let n = ${N}u;
  if (id.x >= n || id.y >= n) { return; }
  var s = 0.0;
  for (var k = 0u; k < n; k++) { s += a[id.y * n + k] * b[k * n + id.x]; }
  c[id.y * n + id.x] = s;
}`

export type GpuBench = { ok: true; gflops: number; adapter: string } | { ok: false; message: string }

export async function webgpuMatmul(): Promise<GpuBench> {
  const gpu = (globalThis.navigator as any)?.gpu
  if (!gpu) return { ok: false, message: "WebGPU is not available in this window." }
  let device: any
  try {
    const adapter = await gpu.requestAdapter({ powerPreference: "high-performance" })
    if (!adapter) return { ok: false, message: "No WebGPU adapter found." }
    device = await adapter.requestDevice()
    return await run(adapter, device)
  } catch (e) {
    return { ok: false, message: String(e) }
  } finally {
    device?.destroy()
  }
}

async function run(adapter: any, device: any): Promise<GpuBench> {
  const bytes = N * N * 4
  const data = new Float32Array(N * N).map((_, i) => (i % 7) / 7)
  const STORAGE = 0x80
  const COPY_DST = 0x8 // GPUBufferUsage flags
  const buf = (usage: number) => device.createBuffer({ size: bytes, usage })
  const a = buf(STORAGE | COPY_DST)
  const b = buf(STORAGE | COPY_DST)
  const c = buf(STORAGE)
  device.queue.writeBuffer(a, 0, data)
  device.queue.writeBuffer(b, 0, data)
  const pipeline = device.createComputePipeline({ layout: "auto", compute: { module: device.createShaderModule({ code: SHADER }), entryPoint: "main" } })
  const group = device.createBindGroup({
    layout: pipeline.getBindGroupLayout(0),
    entries: [a, b, c].map((buffer, binding) => ({ binding, resource: { buffer } })),
  })
  const pass = () => {
    const enc = device.createCommandEncoder()
    const p = enc.beginComputePass()
    p.setPipeline(pipeline)
    p.setBindGroup(0, group)
    p.dispatchWorkgroups(N / 16, N / 16)
    p.end()
    device.queue.submit([enc.finish()])
  }
  pass() // warm-up: compiles the pipeline outside the timing
  await device.queue.onSubmittedWorkDone()
  const t0 = performance.now()
  for (let i = 0; i < ROUNDS; i++) pass()
  await device.queue.onSubmittedWorkDone()
  const s = (performance.now() - t0) / 1000
  const info = adapter.info ?? {}
  return { ok: true, gflops: (2 * N ** 3 * ROUNDS) / s / 1e9, adapter: info.description || info.vendor || "GPU" }
}
