// Tweaks calls (Contract "Tweaks") and the browser-only sample catalog. The real library
// (~150, credited, a source link each) is the backend's compiled catalog; this sample is a
// small slice so the preview has something to show, always marked as sample.
import { call } from "@/lib/api/call"
import type { ApplyReply, Batch, Step, Tweak } from "./queue"

type S = [id: string, name: string, category: string, what: string, costs: string[], extra?: Partial<Tweak>]
const reg = (target: string, name: string, from: string, to: string): Step => ({ kind: "registry", target, name, from, to })
const MOUSE = "HKCU\\Control Panel\\Mouse"
const ROWS: S[] = [
  ["ultimate-plan", "Ultimate Performance power plan", "Power", "Keeps the CPU at full speed instead of parking cores.", ["More power"], { steps: [{ kind: "plan", target: "Power plan", name: "Active plan", from: "Balanced", to: "Ultimate Performance" }] }],
  ["usb-suspend-off", "USB selective suspend off", "Power", "Stops Windows sleeping USB devices (mice, DACs) mid-game.", ["More power"]],
  ["core-parking-off", "Core parking off", "Power", "All cores stay awake for sudden load.", ["More power", "More heat"], { evidence: "unproven" }],
  ["game-mode", "Game Mode on", "Gaming", "Windows gives the game priority and holds updates while it runs.", []],
  ["hags", "Hardware GPU scheduling", "Gaming", "The GPU manages its own memory queue; lower latency with frame generation.", ["Needs reboot"], { needsReboot: true, steps: [reg("HKLM\\SYSTEM\\CurrentControlSet\\Control\\GraphicsDrivers", "HwSchMode", "1", "2")] }],
  ["fso-off", "Fullscreen optimizations off", "Gaming", "True exclusive fullscreen for older games.", ["Alt-Tab is slower"], { evidence: "unproven" }],
  ["game-dvr-off", "Game Bar recording off", "Gaming", "Stops background capture that costs a few frames.", ["No instant replays"], { steps: [reg("HKCU\\System\\GameConfigStore", "GameDVR_Enabled", "1", "0")] }],
  ["timer-res", "High timer resolution", "Latency", "Windows wakes threads on a finer clock.", ["More power"]],
  ["mouse-accel-off", "Mouse acceleration off", "Latency", "One hand movement always moves the cursor the same distance.", [], { steps: [reg(MOUSE, "MouseSpeed", "1", "0"), reg(MOUSE, "MouseThreshold1", "6", "0"), reg(MOUSE, "MouseThreshold2", "10", "0")] }],
  ["mmcss-games", "Multimedia scheduler: games first", "Latency", "Raises the scheduling class games get from MMCSS.", [], { evidence: "unproven" }],
  ["nagle-off", "Nagle's algorithm off", "Network", "Small game packets go out at once instead of being bundled.", ["More packets"], { evidence: "unproven" }],
  ["delivery-opt-off", "Delivery Optimization sharing off", "Network", "Your PC stops uploading Windows updates to others.", []],
  ["throttle-off", "Network throttling off", "Network", "Removes the cap Windows puts on traffic while media plays.", [], { evidence: "unproven" }],
  ["telemetry-min", "Telemetry to minimum", "Privacy", "Sends Microsoft only the required diagnostic data.", []],
  ["ad-id-off", "Advertising ID off", "Privacy", "Apps cannot track you with one shared ad id.", [], { steps: [reg("HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\AdvertisingInfo", "Enabled", "1", "0")] }],
  ["activity-off", "Activity history off", "Privacy", "Windows stops keeping a timeline of what you open.", ["No Timeline"]],
  ["copilot-off", "Copilot off", "Windows", "Removes Copilot from the taskbar and its background process.", []],
  ["bing-search-off", "Web results in Start off", "Windows", "Start searches only your PC; faster and private.", []],
  ["widgets-off", "Widgets off", "Windows", "Stops the Widgets board and its WebView processes.", []],
  ["sysmain-off", "SysMain off on SSD-only PCs", "Windows", "No memory spent preloading apps the SSD opens fast anyway.", ["Slower first launches"], { evidence: "unproven" }],
  ["cuda-fallback-off", "CUDA system-memory fallback off", "AI/CUDA", "AI jobs fail fast instead of spilling into slow system RAM.", ["Out-of-memory errors"]],
  ["page-file-big", "Bigger page file", "AI/CUDA", "Stops crashes when memory runs out under big model loads.", ["Uses disk space"]],
  ["vbs-off", "Memory integrity (VBS) off", "Gaming", "About 4 % more speed in games on some CPUs.", ["Less security", "Breaks WSL2", "Needs reboot"], { expert: true, needsReboot: true }],
  ["spectre-off", "Spectre mitigations off", "Latency", "Removes CPU side-channel protection for a little speed.", ["Less security", "Needs reboot"], { expert: true, needsReboot: true, evidence: "unproven" }],
  ["defender-rt-off", "Defender real-time scanning off", "Windows", "No scan on every file open.", ["Less security"], { expert: true }],
]

let sampleOn = new Set(["game-mode", "telemetry-min", "ad-id-off"])
const sampleBatches: Batch[] = [{ batchId: "sample-1", t: Date.now() / 1000 - 2 * 86400, on: ["game-mode", "telemetry-min", "ad-id-off"], off: [], restorePoint: true }]

export function sampleTweaks(): Tweak[] {
  return ROWS.map(([id, name, category, what, costs, extra]) => ({
    id, name, category, what, costs, evidence: "proven", source: "https://github.com/ChrisTitusTech/winutil", expert: false,
    needsAdmin: true, needsReboot: false, state: sampleOn.has(id) ? "on" : "off", ...extra,
  }))
}

const sampleApply = (on: string[], off: string[]): ApplyReply => {
  sampleOn = new Set([...sampleOn, ...on].filter((id) => !off.includes(id)))
  const batch = { batchId: `sample-${Date.now()}`, t: Date.now() / 1000, on, off, restorePoint: true }
  sampleBatches.unshift(batch)
  return { ok: true, applied: [...on, ...off], failed: [], restorePoint: true, batchId: batch.batchId, message: "Sample: nothing changed on your PC." }
}

export const tweaksApply = (on: string[], off: string[]) => call<ApplyReply>("tweaks_apply", { on, off }, () => sampleApply(on, off))
export const tweaksUndoAll = () =>
  call<ApplyReply>("tweaks_undo_all", {}, () => sampleApply([], [...sampleOn]))
export const sampleHistory = () => [...sampleBatches]
