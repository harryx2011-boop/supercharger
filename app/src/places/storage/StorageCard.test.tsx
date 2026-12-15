import { describe, expect, it } from "vitest"
import { renderToStaticMarkup } from "react-dom/server"
import { sampleOverview } from "@/features/storage/api"
import { CATEGORIES } from "@/features/storage/categories"
import { StatusLine } from "./StatusLine"
import { StorageCard } from "./StorageCard"

const GB = 1024 ** 3
const drive = { mount: "C:", label: "Windows", fs: "NTFS", totalBytes: 1000 * GB, freeBytes: 412 * GB }
const cats = [
  { id: "apps", bytes: 58.2 * GB },
  { id: "games", bytes: 171.6 * GB },
  { id: "videos", bytes: 64.1 * GB },
  { id: "system", bytes: 69.2 * GB },
  { id: "caches", bytes: 28.6 * GB },
  { id: "recycleBin", bytes: 2.3 * GB },
]
const noop = () => {}
const render = (over: Partial<Parameters<typeof StorageCard>[0]> = {}) =>
  renderToStaticMarkup(<StorageCard drive={drive} junk={sampleOverview().junk} categories={cats} scanning={false} path="" scanError={null} resetKey={null} onRescan={noop} onCancel={noop} {...over} />)
const states = (html: string) => Object.fromEntries([...html.matchAll(/<g data-cat="([^"]+)" data-state="([^"]+)"/g)].map((m) => [m[1], m[2]]))

describe("StorageCard", () => {
  it("S17: shows the used figure, the drive size, every category in the legend and the free space", () => {
    const html = render()
    expect(html).toContain("588.0 GB")
    expect(html).toContain("of 1000 GB used")
    for (const k of CATEGORIES) expect(html).toContain(`aria-label="${k.label}, `)
    expect(html).toContain('aria-label="Games, 171.6 GB"')
    expect(html).toContain("412.0 GB free on C:")
    expect(Object.values(states(html)).every((s) => s === "on")).toBe(true)
  })

  it("S17: a hovered or focused category lights its block, dims the others and names itself above the bar", () => {
    const html = render({ active: "videos" })
    const s = states(html)
    expect(s.videos).toBe("lit")
    expect(Object.entries(s).filter(([id]) => id !== "videos").every(([, v]) => v === "dim")).toBe(true)
    const line = html.indexOf("Videos</span>")
    expect(line).toBeGreaterThan(-1)
    expect(line).toBeLessThan(html.indexOf("<g data-cat="))
    expect(html).toContain("3rd largest, 16% of what is used.")
    expect(html).toMatch(/aria-label="Videos, [^"]*"[^>]*data-active="true"/)
  })

  it("S17: a category of 0 bytes keeps its legend row at 0 MB and has no block in the bar", () => {
    const html = render()
    expect(html).toContain('aria-label="Music, 0 MB"')
    expect(html).not.toContain('data-cat="music"')
  })

  it("S17: a drive that is 99% full says so first and still draws a bar that fits", () => {
    const html = render({ drive: { ...drive, freeBytes: 10 * GB }, categories: [{ id: "apps", bytes: 500 * GB }, { id: "games", bytes: 480 * GB }] })
    expect(html).toContain("Almost full.")
    expect(html).toContain("10.0 GB free on C:")
    expect(html).toMatch(/text-status-warn[^>]*>Almost full\.</)
    expect(Object.keys(states(html))).toEqual(["apps", "games"])
  })

  it("S17: a nearly empty drive still shows each small category as a block", () => {
    const html = render({ drive: { ...drive, freeBytes: 990 * GB }, categories: [{ id: "apps", bytes: 6 * GB }, { id: "music", bytes: 0.2 * GB }, { id: "other", bytes: 0.1 * GB }] })
    expect(Object.keys(states(html))).toEqual(["apps", "music", "other"])
    expect(html).toContain("990.0 GB free on C:")
  })

  it("S18: the card offers the one action with its cost stated, and nothing runs yet", () => {
    const html = render()
    expect(html).toContain("Caches take 28.6 GB. Clearing cannot be undone; apps rebuild them.")
    expect(html).toMatch(/<button[^>]*>Clear caches…<\/button>/)
    expect(html).not.toContain("Clear 28.6 GB")
    expect(html).not.toContain('aria-label="What would be cleared"')
  })

  it("S18: when nothing big can be cleared the advice and the button are absent", () => {
    const html = render({ categories: [{ id: "apps", bytes: 100 * GB }, { id: "caches", bytes: 0.2 * GB }] })
    expect(html).not.toContain("Clear caches")
    expect(html).not.toContain("cannot be undone")
  })

  it("S18: while scanning the line reads Calculating with the folder, the figure counts and Rescan is off", () => {
    const html = render({ scanning: true, path: "C:\\Users\\Harry\\AppData", categories: cats.map((c) => ({ ...c, bytes: c.bytes / 4 })) })
    expect(html).toContain("Calculating")
    expect(html).toMatch(/<span class="[^"]*font-mono[^"]*"[^>]*>C:\\Users\\Harry\\AppData<\/span>/)
    expect(html).toContain("data-counting")
    expect(html).toMatch(/<button[^>]*disabled=""[^>]*>[^]*?Rescan<\/button>/)
    expect(html).toContain("Looking for things you can clear")
    expect(html).not.toContain("Clear caches")
  })

  it("S18: a scan that failed says so on the line and Rescan stays available", () => {
    const html = render({ scanError: "Access is denied." })
    expect(html).toContain("Could not scan C:. Access is denied.")
    expect(html).not.toMatch(/<button[^>]*disabled=""[^>]*>[^]*?Rescan<\/button>/)
  })
})

describe("StatusLine", () => {
  it("S18: while the action runs the line reads Emptying with the item and its place in the run", () => {
    const html = renderToStaticMarkup(<StatusLine view={{ kind: "emptying", name: "Shader caches", index: 1, of: 4 }} />)
    expect(html).toContain("Emptying Shader caches")
    expect(html).toContain("2 of 4")
  })

  it("S18: a failed run is stated in words on the line", () => {
    const html = renderToStaticMarkup(<StatusLine view={{ kind: "failed", text: "Could not clear Shader caches. Access is denied." }} />)
    expect(html).toContain("Could not clear Shader caches. Access is denied.")
    expect(html).toContain("text-destructive")
  })
})
