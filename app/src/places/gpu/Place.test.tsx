/// <reference types="node" />
import { readdirSync, readFileSync } from "node:fs"
import { join } from "node:path"
import { fileURLToPath } from "node:url"
import { describe, expect, it, vi } from "vitest"
import { renderToStaticMarkup } from "react-dom/server"

vi.mock("@tauri-apps/api/core", () => ({ isTauri: () => false, invoke: async () => ({}) }))
vi.mock("@tauri-apps/api/event", () => ({ listen: async () => () => {} }))
vi.mock("@tauri-apps/plugin-opener", () => ({ openUrl: async () => {} }))
// The running-job store reads an external store with no server snapshot; markup tests see it idle.
vi.mock("@/features/gpu/gpu-job", () => ({ useGpuJob: () => null, currentGpuJob: () => null, trackGpuJob: () => {}, endGpuJob: () => {}, stopGpuJob: async () => true }))

const { default: Place } = await import("./Place")
const { ClocksRows } = await import("./Clocks")
const { FanRows } = await import("./Fan")
const { SensorRows } = await import("./Sensors")
const { DriverRows } = await import("./Driver")
const { VersionRows, PresetRows, OllamaRows, VramRows } = await import("./CudaParts")
const { GpuApplyBar } = await import("./GpuApplyBar")
const { AppliedRow } = await import("./Power")
const { cudaTarget } = await import("./sectionScroll")
const { emptyEdits } = await import("./queue")
const cuda = await import("@/features/cuda/api")
const checkup = await import("@/features/checkup/checkup")
const tools = await import("@/features/gpu/tools")

const here = fileURLToPath(new URL(".", import.meta.url))
const count = (html: string, text: string) => html.split(text).length - 1
const gpu = { name: "Sample GPU", util: 40, tempC: 61, watts: 128, vramUsed: 5.1 * 1024 ** 3, vramTotal: 8 * 1024 ** 3, limitMinW: 125, limitMaxW: 240, limitDefaultW: 215, fans: 1, limitW: 215, fanAuto: true, coreMhz: 1845, memMhz: 7000, fanPct: 46 }
const sensors = { clock: [1800, 1850], temp: [60, 61], power: [120, 128], fan: [45, 46], vram: [5, 5.1] }
const live = { snap: { gpu }, sensors } as never

describe("GPU place", () => {
  it("the sections run Power, Clocks, Fan, Curve, Sensors, Stress test, Auto-tune, Driver and, last, CUDA and AI", () => {
    const html = renderToStaticMarkup(<Place live={live} />)
    expect([...html.matchAll(/<h2[^>]*>([^<]*)<\/h2>/g)].map((m) => m[1])).toEqual(["Power", "Clocks", "Fan", "Curve", "Sensors", "Stress test", "Auto-tune", "Driver", "CUDA and AI"])
  })

  it("the place pads itself with the gutter and draws no title, Sample data marker, backdrop or sparkle", () => {
    const html = renderToStaticMarkup(<Place live={live} />)
    expect(html).toContain("px-(--gutter)")
    expect(html).not.toMatch(/<h1|Sample data|backdrop|sparkle/i)
  })

  it("the old CUDA tab id opens the last section; the old GPU id opens the top", () => {
    expect(cudaTarget("cuda")).toBe("cuda")
    expect(cudaTarget("gpu")).toBeNull()
    expect(cudaTarget(undefined)).toBeNull()
    expect(renderToStaticMarkup(<Place live={live} section="cuda" />)).toContain('id="cuda"')
  })

  it("there is one Apply bar, closed until something waits, and no per-panel Apply button", () => {
    const html = renderToStaticMarkup(<Place live={live} />)
    expect(count(html, 'aria-label="Pending changes"')).toBe(1)
    expect(html).toContain('data-open="false"')
    expect(html).not.toMatch(/>Apply (power|fan|curve)/)
  })

  it("no file of the place imports the old SampleMark, StatusPill, Panel or the old GPU Apply button", () => {
    for (const f of readdirSync(here).filter((f) => /\.tsx?$/.test(f) && !/\.test\./.test(f))) {
      expect(readFileSync(join(here, f), "utf8"), f).not.toMatch(/SampleMark|StatusPill|ui\/panel|gpu\/ApplyBar|res-state/)
    }
  })

  it("without an NVIDIA GPU the place says so once and keeps the curve, driver and CUDA sections", () => {
    const html = renderToStaticMarkup(<Place live={{ snap: { gpu: null }, sensors } as never} />)
    expect(count(html, "No NVIDIA GPU found.")).toBe(1)
    expect(html).toContain("Driver")
  })
})

describe("Apply bar", () => {
  const bar = (edits: Partial<typeof emptyEdits>, busy = false) => renderToStaticMarkup(<GpuApplyBar edits={{ ...emptyEdits, ...edits }} busy={busy} onApply={() => {}} onDiscard={() => {}} />)

  it("S: closed and inert with no changes", () => {
    expect(bar({})).toContain('data-open="false"')
  })

  it("open with the count, the names, Discard and one yellow Apply button", () => {
    const html = bar({ power: 190, core: 90 })
    expect(html).toContain('data-open="true"')
    expect(html).toContain("2 changes waiting.")
    expect(html).toContain("Power limit 190 W")
    expect(html).toContain(">Discard<")
    expect(html).toContain("Apply 2 changes")
    expect(count(html, "bg-primary")).toBe(1)
  })

  it("busy shows Applying and disables both buttons", () => {
    const html = bar({ core: 90 }, true)
    expect(html).toContain("Applying")
    expect(count(html, 'disabled=""')).toBe(2)
  })
})

describe("Power", () => {
  it("what is on the card now: stock says so, a changed card names each change and offers Reset to stock", () => {
    const stock = renderToStaticMarkup(<AppliedRow res={{ kind: "live", data: { powerLimitW: 215, stockLimitW: 215, coreOffsetMhz: 0, memOffsetMhz: 0, fanAuto: true, curveDeltas: 0 } }} busy={false} onReset={() => {}} />)
    expect(stock).toContain("Stock settings")
    expect(stock).toContain('disabled=""')
    const changed = renderToStaticMarkup(<AppliedRow res={{ kind: "live", data: tools.sampleApplied() }} busy={false} onReset={() => {}} />)
    expect(changed).toContain("Power 230 W (stock 215 W)")
    expect(changed).toContain("Core +90 MHz")
    expect(changed).toContain("Reset to stock")
    expect(changed).not.toContain('disabled=""')
  })
})

describe("Clocks", () => {
  it("each offset is a labelled range with its value in mono; untouched reads Unchanged", () => {
    const html = renderToStaticMarkup(<ClocksRows core={null} mem={200} onCore={() => {}} onMem={() => {}} />)
    expect(html).toContain('aria-label="Core clock offset"')
    expect(html).toContain('aria-label="Memory clock offset"')
    expect(html).toContain("Unchanged")
    expect(html).toContain("+200 MHz")
    expect(html).toContain('min="-990"')
    expect(html).toContain('max="6000"')
    expect(html).toContain('step="15"')
  })
})

describe("Fan", () => {
  const rows = (edit: Parameters<typeof FanRows>[0]["edit"], cardAuto = true) => renderToStaticMarkup(<FanRows fans={1} cardAuto={cardAuto} edit={edit} onEdit={() => {}} />)

  it("automatic: the On word beside the switch and no points", () => {
    const html = rows(null)
    expect(html).toMatch(/>On</)
    expect(html).toContain('aria-label="Automatic fan"')
    expect(html).not.toContain("Add point")
  })

  it("on your own curve: the preview, a row of ranges per point and Add point", () => {
    const html = rows({ auto: false, points: [{ tempC: 40, speedPct: 30 }, { tempC: 60, speedPct: 50 }, { tempC: 75, speedPct: 75 }] })
    expect(html).toMatch(/>Off</)
    expect(html).toContain("<polyline")
    expect(html).toContain('aria-label="Point 3 temperature"')
    expect(html).toContain('aria-label="Point 3 speed"')
    expect(html).toContain("Add point")
  })

  it("at two points Remove is off, at eight Add point is off", () => {
    const two = rows({ auto: false, points: [{ tempC: 40, speedPct: 30 }, { tempC: 60, speedPct: 50 }] })
    expect(two.match(/<button[^>]*aria-label="Remove point \d"[^>]*disabled=""/g)).toHaveLength(2)
    const eight = rows({ auto: false, points: Array.from({ length: 8 }, (_, i) => ({ tempC: 30 + i * 8, speedPct: 20 + i * 10 })) })
    expect(eight).toMatch(/disabled=""[^>]*>Add point/)
  })
})

describe("Sensors", () => {
  it("five ruled rows with the current value and its unit; a sensor the card lacks says so", () => {
    const html = renderToStaticMarkup(<SensorRows sensors={{ ...sensors, fan: [NaN] }} vramTotalGb={8} limitW={240} />)
    for (const l of ["Core clock", "Temperature", "Power", "Fan", "VRAM"]) expect(html).toContain(l)
    expect(html).toContain("1850 MHz")
    expect(html).toContain("61 °C")
    expect(html).toContain("This card does not report it")
  })
})

describe("Driver", () => {
  const view = (d: ReturnType<typeof checkup.sampleDriver>) => renderToStaticMarkup(<DriverRows d={d} busy={false} onAgain={() => {}} onSkip={() => {}} />).replace(/&#x27;/g, "'")

  it("an update is a word, the installed version, NVIDIA's page, release notes and Skip", () => {
    const html = view(checkup.sampleDriver())
    expect(html).toContain("566.14")
    expect(html).toContain("Update out")
    expect(html).toContain("Open NVIDIA's page")
    expect(html).toContain("Release notes")
    expect(html).toContain("Skip 566.36")
    expect(html).toContain("Check now")
    expect(html).toContain("Supercharger never installs drivers.")
  })

  it("up to date has no page button and no Skip", () => {
    const html = view({ ...checkup.sampleDriver(), status: "current", latest: "566.14" })
    expect(html).toContain("Up to date")
    expect(html).not.toContain("Open NVIDIA's page")
    expect(html).not.toContain("Skip ")
  })

  it("a link that is not NVIDIA's is never offered", () => {
    const html = view({ ...checkup.sampleDriver(), pageUrl: "https://evil.example/x", notesUrl: "https://evil.example/n" })
    expect(html).not.toContain("Open NVIDIA's page")
    expect(html).not.toContain("Release notes")
  })
})

describe("CUDA and AI parts", () => {
  it("versions are ruled fact rows; PyTorch offers Check PyTorch until probed", () => {
    const html = renderToStaticMarkup(<VersionRows info={cuda.sampleInfo()} probe={false} onProbe={() => {}} />)
    for (const l of ["GPU", "Driver", "CUDA", "Compute capability", "PyTorch"]) expect(html).toContain(l)
    expect(html).toContain("Check PyTorch")
  })

  it("presets carry the On or Off word beside each switch", () => {
    const html = renderToStaticMarkup(<PresetRows list={cuda.samplePresets()} onToggle={() => {}} />)
    expect(count(html, 'role="switch"')).toBe(4)
    expect(count(html, ">Off<")).toBe(4)
    expect(html).toContain("PYTORCH_CUDA_ALLOC_CONF=")
  })

  it("Ollama says whether it runs and lists each model with its size", () => {
    const html = renderToStaticMarkup(<OllamaRows info={cuda.sampleInfo()} />)
    expect(html).toContain("Running")
    expect(html).toContain("llama3.1:8b")
    expect(html).toContain("Not loaded")
  })

  it("video memory by app is a sorted table of dedicated and shared memory", () => {
    const html = renderToStaticMarkup(<VramRows list={cuda.sampleVramApps()} />)
    expect(html.indexOf("ollama_llama_server.exe")).toBeLessThan(html.indexOf("dwm.exe"))
    expect(html).toContain("Dedicated")
    expect(html).toContain("Shared")
  })
})
